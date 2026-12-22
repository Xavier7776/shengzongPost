import type { Material } from '@/lib/db/note-learning'
import type { Answer, Relation, Links } from '@/features/notes/learning'
import { textOK, type Quiz } from '@/features/notes/model'
import { isRecord } from '@/features/questions/model'

const segmenter = new Intl.Segmenter('zh-CN', { granularity: 'word' })
const common = new Set('ai 提炼 补充 待核对 笔记 原文 识别 示例 代码 使用 什么 为什么 如何 可以 需要 通过 一个 以及 进行 问题 知识点 核心 概念 注意 分析 函数 下面 方法'.split(' '))
function terms(text: string) {
  const words = new Set<string>()
  for (const {segment, isWordLike} of segmenter.segment(text.normalize('NFKC').toLowerCase())) {
    if (!isWordLike || segment.length < 2 || common.has(segment) || /^\d+$/.test(segment)) continue
    words.add(segment)
    if (segment.includes('_')) for (const bit of segment.split('_')) if (bit.length > 2) words.add(bit)
  }
  return words
}
function weight(texts: string[]) {
  const sets = texts.map(terms)
  const count = new Map<string, number>()
  for (const set of sets) for (const word of set) count.set(word, (count.get(word) ?? 0) + 1)
  return { sets, value: (word: string) => 1 + Math.log((sets.length + 1) / (1 + (count.get(word) ?? 0))) }
}

export function connections(active: Material, notes: Material[]): Links {
  const title = terms(active.title)
  const {sets, value} = weight(notes.map(n => n.title + '\n' + n.text.slice(0,12000)))
  const focus = sets[notes.indexOf(active)] ?? terms(active.text + '\n' + active.title)
  const linked: Relation[] = []
  const scored = notes.flatMap((note,i) => {
    if (active.id === note.id) return []
    const {id,title:label,folder} = note
    if (note.linked) { linked.push({ id, title:label, reason:folder || '未分类' }); return [] }
    const heading = terms(label)
    const score = (word: string) => value(word) * (1 + Number(title.has(word)) + Number(heading.has(word)))
    const both = Array.from(sets[i]).filter(w => focus.has(w)).sort((a,b) => score(b)-score(a))
    if (!both.length || (both.length === 1 && !heading.has(both[0]) && !title.has(both[0]))) return []
    const rank = both.reduce((s,w) => s + score(w),0) / Math.sqrt(sets[i].size + 5)
    return [{ rank, row:{ id, title:label, reason:'共同概念 · ' + both.slice(0,3).join('、') } }]
  })
  return { linked, related:scored.sort((a,b) => b.rank-a.rank).slice(0,5).map(s => s.row) }
}

export type Passage = { id: string; title: string; text: string }
export function retrieve(notes: Material[], active: string | null, question: string, prior: string, includeLinked = false) {
  const chunks: Passage[] = []
  for (const note of notes) {
    for (let offset = 0; offset < note.text.length; offset += 1050) {
      chunks.push({ id:note.id,title:note.title,text:note.text.slice(offset, offset+1200) })
      if (offset+1200 >= note.text.length) break
    }
  }
  const query = terms(question)
  const earlier = terms(prior)
  const {sets, value} = weight(chunks.map(c => c.text))
  const ranked = chunks.map((chunk,i) => {
    const title = terms(chunk.title)
    let score = chunk.id === active ? 0.5 : includeLinked ? 0.25 : 0
    for (const w of query) {
      if (sets[i].has(w)) score += value(w)
      if (title.has(w)) score += 1.5
    }
    for (const w of earlier) if (sets[i].has(w) || title.has(w)) score += 0.4
    return { chunk,score }
  }).sort((a,b) => b.score-a.score)
  const result: Passage[] = []
  for (const {chunk,score} of ranked) {
    if (!score) break
    if (result.filter(c => c.id === chunk.id).length >= (notes.length > 1 ? 3 : 8)) continue
    result.push(chunk)
    if (result.length === 8) break
  }
  return result
}

export const noAnswer: Answer = { answer:'在所选笔记中没有找到足够依据。试试换一个关键词或扩大提问范围。', sources:[] }

// Resolve model indexes against server-side passages and require a verbatim quote.
export function grounded(raw: unknown, sources: Passage[]): Answer {
  if (!isRecord(raw) || !textOK(raw.answer,3200) || !raw.answer.trim() || !Array.isArray(raw.sources)) return noAnswer
  const refs: Answer['sources'] = []
  for (const ref of raw.sources) {
    if (!isRecord(ref) || typeof ref.index !== 'number' || !Number.isInteger(ref.index) || !textOK(ref.quote,350)) return noAnswer
    const passage = sources[ref.index-1]
    const quote = ref.quote.trim()
    if (!passage || quote.length < 2 || !passage.text.includes(quote)) return noAnswer
    if (!refs.some(r => r.id === passage.id && r.quote === quote)) refs.push({ id:passage.id, title:passage.title, quote })
  }
  return refs.length ? { answer:raw.answer, sources:refs } : noAnswer
}

export function suggestions(raw: unknown, sources: Passage[]): Relation[] {
  if (!isRecord(raw) || !Array.isArray(raw.links)) throw new Error('invalid')
  const out: Relation[] = []
  for (const link of raw.links) {
    if (!isRecord(link) || typeof link.index !== 'number' || !Number.isInteger(link.index) ||
        !textOK(link.reason,180) || !link.reason.trim()) continue
    const note = sources[link.index-1]
    if (note && !out.some(n => n.id === note.id)) out.push({ id:note.id, title:note.title, reason:link.reason })
  }
  return out.slice(0,4)
}

export function questions(raw: unknown, text: string): Quiz[] {
  if (!isRecord(raw) || !Array.isArray(raw.quiz)) throw new Error('invalid')
  const out: Quiz[] = []
  for (const q of raw.quiz) {
    if (!isRecord(q) || !textOK(q.question,500) || !q.question.trim() || !textOK(q.answer,1600) ||
        !q.answer.trim() || !textOK(q.quote,350) || q.quote.trim().length < 2 || !text.includes(q.quote.trim())) continue
    out.push({ question:q.question.trim(), answer:q.answer.trim() })
  }
  return out.slice(0,3)
}
