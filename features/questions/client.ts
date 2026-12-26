import { experimentProject, emptyImages, parseBackup, type Draft, type Images, type Question } from './model'

const endpoint = '/api/admin/questions'
async function request<T>(url: string, options?: RequestInit): Promise<T> {
  const response = await fetch(url, { cache: 'no-store', ...options })
  const result = await response.json()
  if (!response.ok) throw new Error(result.error || '操作失败，请重试。')
  return result
}

export const imageUrl = (t: Question) => `${endpoint}?id=${t.id}&revision=${t.revision}`
export async function readDraft(t: Question): Promise<Draft> {
  const { q, a, c, project, fav, archived, mistakes } = t
  const images = t.qCount + t.aCount ? await request<Images>(imageUrl(t)) : emptyImages()
  return { q, a, c, project, fav, archived, mistakes, images }
}

export async function write(owner: number, data: object) {
  const result = await request<{ revision: number }>(endpoint, {
    method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ ...data, owner }),
  })
  return result.revision
}

export async function save(owner: number, draft: Draft, existing?: Question, noteId?: string): Promise<Question> {
  const id = existing?.revision ? existing.id : crypto.randomUUID()
  const revision = await write(owner, { type: 'save', item: draft, id, noteId, revision: existing?.revision ?? 0 })
  const { images, ...entry } = draft
  const createdDay = existing?.createdDay ?? new Intl.DateTimeFormat('sv-SE', { timeZone: 'Asia/Shanghai' }).format(new Date())
  return { ...entry, id, revision, createdDay, qCount: images.q.length, aCount: images.a.length }
}

export async function download(items: Question[], name = '题屿题库') {
  const parts = ['{"version":2,"items":[']
  for (const item of items) {
    if (parts.length > 1) parts.push(',')
    parts.push(JSON.stringify(await readDraft(item)))
  }
  parts.push(']}')
  const link = document.createElement('a')
  link.href = URL.createObjectURL(new Blob(parts, { type: 'application/json' }))
  link.download = `${name}-${new Date().toLocaleDateString('sv-SE')}.json`
  link.click()
  setTimeout(() => URL.revokeObjectURL(link.href), 30000)
}

const key = (t: Draft | Question) => JSON.stringify([t.q, t.a, t.c, t.project])
export async function restore(source: File, owner: number, items: Question[], add: (t: Question) => void, experiments = false) {
  let data
  try { data = JSON.parse(await source.text()) } catch { throw new Error('请选择题屿导出的 JSON 备份。') }
  const backup = parseBackup(data)
  const drafts = backup.filter(t => (t.project === experimentProject) === experiments)
  if (drafts.length !== backup.length) {
    const other = experiments ? '我的题库' : experimentProject
    if (!drafts.length) throw new Error(`请到「${other}」导入这份备份。`)
    if (!window.confirm(`只导入当前板块的 ${drafts.length} 条内容？其他内容请到「${other}」单独导入。`)) {
      throw new Error('已取消导入')
    }
  }
  const known = new Map<string, Question[]>()
  for (const t of items) known.set(key(t), [...(known.get(key(t)) ?? []), t])
  let count = 0
  try {
    for (const draft of drafts.reverse()) {
      const matches = known.get(key(draft)) ?? []
      let duplicate = false
      for (const match of matches) {
        if (match.qCount !== draft.images.q.length || match.aCount !== draft.images.a.length) continue
        const { images } = await readDraft(match)
        if (JSON.stringify(images.q) === JSON.stringify(draft.images.q) && JSON.stringify(images.a) === JSON.stringify(draft.images.a)) {
          duplicate = true
          break
        }
      }
      if (duplicate) continue
      const row = await save(owner, draft)
      known.set(key(row), [...matches, row])
      add(row)
      count++
    }
  } catch (error) {
    throw new Error(`已导入 ${count} 题，重新导入可跳过重复题目。${error instanceof Error ? error.message : ''}`)
  }
  return count
}
