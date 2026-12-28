import sharp from 'sharp'
import { getAdminAccountId } from '@/lib/auth'
import { deleteQuestion, markQuestion, questionImage, questionImages, saveQuestion, updateMistakes } from '@/lib/db/private-questions'
import { withWriteGuard } from '@/lib/security/write-guard'
import { logFailure } from '@/lib/security/log'
import type { Draft } from '@/features/questions/model'
import { server } from '@/lib/rust'

export const dynamic = 'force-dynamic'
const headers = { 'Cache-Control': 'private, no-store' }
const reply = (data: object, status = 200) => Response.json(data, { status, headers })
const denied = () => reply({ error: '请重新登录管理员账号。' }, 401)
const invalid = () => reply({ error: '题目或图片格式无效。' }, 400)
const conflict = () => reply({ error: '题目已变更，请刷新页面后重试。' }, 409)

export async function GET(request: Request) {
  try {
    const owner = await getAdminAccountId()
    if (!owner) return denied()
    const params = new URL(request.url).searchParams
    const id = params.get('id') ?? ''
    const query = { id, revision: Number(params.get('revision')), side: params.get('side') ?? undefined, index: Number(params.get('index')) }
    const read = server<{ type: 'invalid' } | { type: 'images'; revision: number } |
      { type: 'image'; revision: number; side: 'q' | 'a'; index: number }>('private.read', { target: 'questions', query })
    if (read.type === 'invalid') return invalid()
    const { revision } = read
    const missing = () => reply({ error: '图片已变更或不存在，请刷新页面。' }, 404)
    if (read.type === 'images') {
      const images = await questionImages(owner, id, revision)
      return images ? reply(images) : missing()
    }
    const image = await questionImage(owner, id, revision, read.side, read.index)
    if (!image) return missing()
    const [prefix, payload] = image.split(',')
    return new Response(new Uint8Array(Buffer.from(payload, 'base64')), {
      headers: { ...headers, 'Content-Type': prefix.slice(5, -7), 'X-Content-Type-Options': 'nosniff' },
    })
  } catch (error) {
    logFailure('admin/questions/read', error)
    return reply({ error: '读取图片失败，请重试。' }, 500)
  }
}

async function validImage(url: string) {
  const [prefix, payload] = url.split(',')
  try {
    const image = sharp(Buffer.from(payload, 'base64'), { limitInputPixels: 16000000 })
    const { format, pages } = await image.metadata()
    if (prefix !== `data:image/${format};base64` || (pages ?? 1) !== 1) return false
    await image.stats()
    return true
  } catch { return false }
}

export const POST = withWriteGuard(async request => {
  const owner = await getAdminAccountId()
  if (!owner) return denied()
  const body = await request.json()
  const decision = server<{ type: 'denied' | 'invalid' | 'mark' | 'mistake' | 'mastered' | 'delete' } |
    { type: 'save'; draft: Draft }>('private.request', { owner, target: 'questions', body })
  if (decision.type === 'denied') return denied()
  if (decision.type === 'invalid') return invalid()
  const { id, revision, fav, archived, noteId } = body
  const { type } = decision
  let next
  if (type === 'save') {
    const { draft } = decision
    for (const image of [...draft.images.q, ...draft.images.a]) {
      if (!await validImage(image)) return invalid()
    }
    next = noteId === undefined ? await saveQuestion(owner, id, revision, draft)
      : await saveQuestion(owner, id, 0, draft, noteId)
  } else if (type === 'mark') {
    next = await markQuestion(owner, id, revision, fav, archived)
  } else if (type === 'mistake' || type === 'mastered') {
    next = await updateMistakes(owner, id, revision, type === 'mastered')
  } else if (type === 'delete') {
    next = await deleteQuestion(owner, id, revision)
  } else return invalid()
  return next ? reply({ revision: next }) : conflict()
})
