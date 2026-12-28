import { planner } from '@/shared/rust/planner'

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

// Both the editor and offline backups use the server's normalization rules.
export function parseDraft(value: unknown): Draft | null {
  try { return planner<Draft | null>('question.draft', value) }
  catch { return null }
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
