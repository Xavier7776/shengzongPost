import sharp from 'sharp'
import { getAdminAccountId } from '@/lib/auth'
import { deleteQuestion, markQuestion, questionImage, questionImages, saveQuestion, updateMistakes } from '@/lib/db/private-questions'
import { withWriteGuard } from '@/lib/security/write-guard'
import { logFailure } from '@/lib/security/log'
import { experimentProject, isRecord, maxImages, parseDraft, validId } from '@/features/questions/model'

export const dynamic = 'force-dynamic'
const headers = { 'Cache-Control': 'private, no-store' }
const reply = (data: object, status = 200) => Response.json(data, { status, headers })
const denied = () => reply({ error: '请重新登录管理员账号。' }, 401)
const invalid = () => reply({ error: '题目或图片格式无效。' }, 400)
const conflict = () => reply({ error: '题目已变更，请刷新页面后重试。' }, 409)
const validRevision = (v: unknown): v is number => typeof v === 'number' && Number.isInteger(v) && v > 0 && v < 2147483647

export async function GET(request: Request) {
  try {
    const owner = await getAdminAccountId()
    if (!owner) return denied()
    const params = new URL(request.url).searchParams
    const id = params.get('id'), revision = Number(params.get('revision'))
    if (!validId(id) || !validRevision(revision)) return invalid()
    const side = params.get('side')
    const missing = () => reply({ error: '图片已变更或不存在，请刷新页面。' }, 404)
    if (side === null) {
      const images = await questionImages(owner, id, revision)
      return images ? reply(images) : missing()
    }
    const index = Number(params.get('index'))
    if ((side !== 'q' && side !== 'a') || !Number.isInteger(index) || index < 0 || index >= maxImages) return invalid()
    const image = await questionImage(owner, id, revision, side, index)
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
  const data: unknown = await request.json()
  if (!isRecord(data)) return invalid()
  const { type, id, revision, fav, archived } = data
  if (owner !== data.owner) return denied()
  if (!validId(id) || !(validRevision(revision) || (type === 'save' && revision === 0))) return invalid()

  let next
  if (type === 'save') {
    const draft = parseDraft(data.item)
    if (!draft) return invalid()
    for (const image of [...draft.images.q, ...draft.images.a]) {
      if (!await validImage(image)) return invalid()
    }
    if (data.noteId !== undefined) {
      if (revision !== 0 || !validId(data.noteId) || draft.project === experimentProject) return invalid()
      next = await saveQuestion(owner, id, 0, draft, data.noteId)
    } else next = await saveQuestion(owner, id, revision, draft)
  } else if (type === 'mark' && typeof fav === 'boolean' && typeof archived === 'boolean') {
    next = await markQuestion(owner, id, revision, fav, archived)
  } else if (type === 'mistake' || type === 'mastered') {
    next = await updateMistakes(owner, id, revision, type === 'mastered')
  } else if (type === 'delete') {
    next = await deleteQuestion(owner, id, revision)
  } else return invalid()
  return next ? reply({ revision: next }) : conflict()
})
