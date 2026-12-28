import sharp from 'sharp'
import { fingerprint } from '@/lib/ai/note-image'
import { duplicateImage } from '@/lib/db/study-captures'
import { noteOwner } from '@/lib/db/note-space'
import { withWriteGuard } from '@/lib/security/write-guard'
import { allowAuthAttempt } from '@/lib/auth-rate-limit'
import { server } from '@/lib/rust'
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
  const id = query.get('id') ?? '', imageId = query.get('imageId') ?? undefined
  const read = server<{ type: 'note' | 'image' | 'invalid' }>('private.read', { target: 'notes', query: { id, imageId } })
  if (read.type === 'note') {
    const note = await loadNote(owner, id)
    return note ? reply(note) : missing()
  }
  if (read.type !== 'image' || !imageId) return invalid()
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
  const body = await request.json()
  // Keep base64 outside Wasm. The existing decoder still checks every attachment.
  const { type } = server<{ type: 'denied' | 'invalid' | 'attach' | 'detach' | 'delete' | 'save' }>('private.request', {
    target: 'notes', owner, body: { ...body, image: undefined }, length: JSON.stringify(body?.draft)?.length,
  })
  if (type === 'denied') return denied()
  if (type === 'invalid') return invalid()
  const { id, revision, draft, imageId, image } = body
  if (type === 'attach' || type === 'detach') {
    if (type === 'detach') {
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
  if (type === 'delete') return await removeNote(owner, id, revision) ? reply({ ok: true }) : conflict()
  if (type !== 'save') return invalid()
  const saved = await writeNote(owner, id, revision, draft)
  return saved ? reply(saved) : conflict()
})
