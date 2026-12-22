import { randomUUID } from 'node:crypto'
import { noteOwner } from '@/lib/db/note-space'
import { withWriteGuard } from '@/lib/security/write-guard'
import { allowAuthAttempt } from '@/lib/auth-rate-limit'
import { dropPending, duplicateImage, fileCapture, history, inbox, pendingImage, removedCount, restoreImages, restoreVersion, stageImage } from '@/lib/db/study-captures'
import { loadNote } from '@/lib/db/study-notes'
import { fingerprint } from '@/lib/ai/note-image'
import { blank, isDraft, textOK } from '@/features/notes/model'
import { mergeDraft } from '@/features/notes/organize'
import { validId } from '@/features/questions/model'

const headers = { 'Cache-Control': 'private, no-store' }
const reply = (value: unknown, status = 200) => Response.json(value, { status, headers })
const denied = () => reply({ error: '请重新登录管理员账号。' }, 401)
const invalid = () => reply({ error: '截图或笔记信息无效。' }, 400)
const stale = () => reply({ error: '笔记已更改，请重新分析或手动确认归属。' }, 409)

export async function GET(request: Request) {
  const owner = await noteOwner(request)
  if (!owner) return denied()
  const params = new URL(request.url).searchParams
  const id = params.get('imageId'), version = params.get('history')
  if (version !== null) {
    if (!validId(version)) return invalid()
    const versions=await history(owner,version)
    if (!params.has('includeRemoved')) return reply(versions)
    return reply({versions,removed:await removedCount(owner,version)})
  }
  if (id === null) return reply(await inbox(owner))
  if (!validId(id)) return invalid()
  const row = await pendingImage(owner, id)
  if (!row) return reply({ error: '截图已处理。' }, 404)
  const [prefix, payload] = row.image.split(',')
  return new Response(new Uint8Array(Buffer.from(payload, 'base64')), {
    headers: { ...headers, 'Content-Type': prefix.slice(5, -7), 'X-Content-Type-Options': 'nosniff' },
  })
}

export const POST = withWriteGuard(async request => {
  const owner = await noteOwner(request)
  if (!owner) return denied()
  const { type, imageId, image, target, revision, version, manual, folder, owner: account } = await request.json()
  if (account !== owner) return denied()
  if (type === 'restoreImages') {
    if (!validId(target) || !Number.isSafeInteger(revision)) return invalid()
    const saved=await restoreImages(owner,target,revision)
    return saved ? reply(saved) : stale()
  }
  if (type === 'restore') {
    if (!validId(target) || !Number.isSafeInteger(version) || !Number.isSafeInteger(revision)) return invalid()
    const saved = await restoreVersion(owner, target, revision, version)
    return saved ? reply(saved) : stale()
  }
  if (!validId(imageId)) return invalid()
  if (type === 'stage') {
    if (!await allowAuthAttempt(request, 'note-upload', String(owner))) return reply({ error: '请稍后再上传。' }, 429)
    const hash = await fingerprint(image)
    if (!hash) return invalid()
    const duplicate = await duplicateImage(owner, hash, image)
    if (duplicate?.trashed) return reply({error:'这张截图在回收站中，请先恢复对应笔记。'},409)
    if (duplicate?.hidden) return reply({error:'这张截图已移除，请在原笔记的历史版本中恢复。'},409)
    if (duplicate) return reply({ duplicate })
    return reply({ pending: await stageImage(owner, imageId, image, hash) })
  }
  if (type === 'discard') {
    await dropPending(owner, imageId)
    return reply({ ok: true })
  }
  const keep = type === 'keep'
  if ((!keep && type !== 'apply') || (target !== null && !validId(target))) return invalid()
  const previous = target ? await loadNote(owner, target) : null
  if (target && !previous) return stale()
  let draft
  if (keep) {
    if (!textOK(folder, 60)) return invalid()
    if ((previous?.revision ?? 0) !== revision) return stale()
    draft = previous ?? { ...blank(), folder }
  } else {
    const plan = (await pendingImage(owner, imageId))?.plan
    if (!plan) return stale()
    if (manual !== true && (target !== plan.target || (previous?.revision ?? 0) !== plan.revision ||
        !['merge','new'].includes(plan.action))) return stale()
    draft = mergeDraft(previous, plan.analysis, imageId)
  }
  if (!isDraft(draft) || JSON.stringify(draft).length > 600000) return reply({ error: '笔记过长，请另存为新笔记。' }, 413)
  const id = target || randomUUID()
  const row = await fileCapture(owner, imageId, id, previous?.revision ?? 0, draft)
  if (!row) return stale()
  return reply({
    entry: { id, folder: draft.folder, title: draft.title, updated: row.updated },
    note: { ...draft, id, revision: row.revision, images: [...(previous?.images ?? []), imageId] },
  })
})
