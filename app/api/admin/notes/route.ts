import sharp from 'sharp'
import { fingerprint } from '@/lib/ai/note-image'
import { duplicateImage } from '@/lib/db/study-captures'
import { noteOwner } from '@/lib/db/note-space'
import { withWriteGuard } from '@/lib/security/write-guard'
import { allowAuthAttempt } from '@/lib/auth-rate-limit'
import { isDraft } from '@/features/notes/model'
import { validId } from '@/features/questions/model'
import { attachImage, loadNote, readImage, removeImage, removeNote, writeNote } from '@/lib/db/study-notes'

const headers = { 'Cache-Control': 'private, no-store' }
const reply = (body: unknown, status = 200) => Response.json(body, { status, headers })
const denied = () => reply({ error: '请重新登录管理员账号。' }, 401)
const invalid = () => reply({ error: '笔记或图片格式无效。' }, 400)
const missing = () => reply({ error: '找不到笔记或截图，请刷新后重试。' }, 404)
const conflict = () => reply({ error: '其他页面已修改这篇笔记。请先复制当前内容，再刷新页面。' }, 409)

export async function GET(request: Request) {
  const owner = await noteOwner(request)
  if (!owner) return denied()
  const query = new URL(request.url).searchParams
  const id = query.get('id'), imageId = query.get('imageId')
  if (!validId(id)) return invalid()
  if (imageId === null) {
    const note = await loadNote(owner, id)
    return note ? reply(note) : missing()
  }
  if (!validId(imageId)) return invalid()
  const data = await readImage(owner, id, imageId)
  if (!data) return missing()
  const [prefix, payload] = data.split(',')
  let bytes = Buffer.from(payload, 'base64')
  let mime = prefix.slice(5, -7)
  if (query.get('thumbnail') === '1') {
    try {
      const small = await sharp(bytes, { limitInputPixels: 16000000 }).rotate()
        .resize(384, 280, { fit: 'inside', withoutEnlargement: true }).webp({ quality: 78 }).toBuffer()
      if (small.length < bytes.length) {
        bytes = small
        mime = 'image/webp'
      }
    } catch { /* Older attachments may only be readable by the browser. */ }
  }
  return new Response(new Uint8Array(bytes), {
    headers: { ...headers, 'Content-Type': mime, 'X-Content-Type-Options': 'nosniff' },
  })
}


export const POST = withWriteGuard(async request => {
  const owner = await noteOwner(request)
  if (!owner) return denied()
  const data = await request.json()
  const { id, revision, type, draft, imageId, image } = data
  if (data.owner !== owner) return denied()
  if (!validId(id)) return invalid()
  if (type === 'attach' || type === 'detach') {
    if (!validId(imageId)) return invalid()
    if (type === 'detach') {
      if (!Number.isInteger(revision) || revision<1) return invalid()
      const result=await removeImage(owner,id,imageId,revision)
      return result?reply(result):conflict()
    }
    if (!await allowAuthAttempt(request, 'upload', String(owner))) return reply({ error: '上传频繁，请稍后重试。' }, 429)
    const hash = await fingerprint(image)
    if (!hash) return invalid()
    const duplicate = await duplicateImage(owner, hash, image)
    if (duplicate?.trashed) return reply({error:'这张截图在回收站中，请先恢复对应笔记。'},409)
    if (duplicate?.hidden) return reply({error:'这张截图已移除，请在原笔记的历史版本中恢复。'},409)
    if (duplicate) return reply({ duplicate })
    return await attachImage(owner, id, imageId, image, hash) ? reply({ ok: true }) : conflict()
  }
  if (!Number.isInteger(revision) || revision < 0 || revision >= 2147483647) return invalid()
  if (type === 'delete' && revision > 0) return await removeNote(owner, id, revision) ? reply({ ok: true }) : conflict()
  if (type !== 'save' || !isDraft(draft) || JSON.stringify(draft).length > 600000) return invalid()
  const saved = await writeNote(owner, id, revision, draft)
  return saved ? reply(saved) : conflict()
})
