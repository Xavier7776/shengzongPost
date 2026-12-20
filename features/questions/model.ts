export const experimentProject = '实验结果对比'

export type Images = { q: string[]; a: string[] }
export type Entry = {
  q: string
  a: string
  c: string
  project: string
  fav: boolean
  archived: boolean
  mistakes: number
}
export type Draft = Entry & { images: Images }
export type Question = Entry & {
  id: string
  revision: number
  createdDay?: string
  qCount: number
  aCount: number
}

export const maxImages = 8
export const maxImageChars = 3600000
export const emptyImages = (): Images => ({ q: [], a: [] })
export const isRecord = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object' && !Array.isArray(v)
export const validId = (v: unknown): v is string =>
  typeof v === 'string' && /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(v)

function validText(v: unknown, limit: number): v is string {
  return typeof v === 'string' && v.length <= limit && !v.includes('\0')
}

function imageList(v: unknown): v is string[] {
  return Array.isArray(v) && v.length <= maxImages && v.every(s =>
    typeof s === 'string' && s.length <= maxImageChars && /^data:image\/(webp|png|jpeg);base64,[A-Za-z0-9+/]+={0,2}$/.test(s))
}

// Accept the original offline JSON fields, including its optional category and favorite.
export function parseDraft(v: unknown): Draft | null {
  if (!isRecord(v)) return null
  const { q, a, c = '', project = '', fav = false, archived = false, mistakes = 0, images = emptyImages() } = v
  if (!validText(q, 8000) || !validText(a, 32000) || !validText(c, 50) || !validText(project, 80) ||
    typeof mistakes !== 'number' || !Number.isInteger(mistakes) || mistakes < 0 || mistakes > 2147483647 ||
    typeof fav !== 'boolean' || typeof archived !== 'boolean' || !isRecord(images) ||
    !imageList(images.q) || !imageList(images.a)) return null
  const all = [...images.q, ...images.a]
  if ((!q.trim() && !images.q.length) || (!a.trim() && !images.a.length) ||
    all.length > maxImages || all.reduce((size, img) => size + img.length, 0) > maxImageChars) return null
  return { q: q.trim(), a: a.trim(), c: c.trim() || '未分类', project: project.trim(),
    fav, archived, mistakes, images: { q: images.q, a: images.a } }
}

export function parseBackup(data: unknown) {
  if (!isRecord(data) || !Array.isArray(data.items) ||
    (data.version !== undefined && data.version !== 1 && data.version !== 2)) {
    throw new Error('请选择题屿导出的 JSON 备份。')
  }
  return data.items.map((value, index) => {
    const draft = parseDraft(value)
    if (!draft) throw new Error(`第 ${index + 1} 题格式或图片大小不符合要求。`)
    return draft
  })
}
