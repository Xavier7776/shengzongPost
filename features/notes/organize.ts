import type { JSONContent } from '@tiptap/core'
import { pendingFolder, studyFolders } from './categories'
import { blank, blocks, parseAnalysis, textOK, type Analysis, type Draft } from './model'
import { isRecord } from '@/features/questions/model'

export type Candidate = { id: string; title: string; folder: string; excerpt: string; revision: number }
export type Plan = {
  analysis: Analysis
  action: 'new' | 'merge' | 'review' | 'duplicate'
  target: string | null
  revision: number
  reason: string
}
export type Pending = { id: string; plan: Plan | null }
export type Version = Draft & { revision: number; created: string; tags?:string[];images?:string[] }
export type Receipt = { id: string; title: string; outcome: string }

export function plain(node: JSONContent): string {
  return node.text ?? node.content?.map(plain).join(['heading','paragraph','codeBlock'].includes(node.type ?? '') ? '' : '\n') ?? ''
}
function clean(text: string) {
  return text.normalize('NFC').trim().replace(/[。！？]+$/, '').replace(/\s+/gu, ' ')
}
function key(s: string) { return s.normalize('NFKC').toLowerCase().replace(/\s/g, '') }

// Keep code case, signs, units and numbers significant. Never discard a changed example on visual similarity alone.
export function mergeDraft(previous: Draft | null, a: Analysis, imageId: string): Draft {
  const old = previous ?? blank()
  const original = old.body.content ?? []
  const lines = plain(old.body).split('\n').map(clean)
  const facts = new Set(lines)
  function novel(text: string) {
    const normalized = clean(text)
    if (!normalized || facts.has(normalized)) return false
    facts.add(normalized)
    return true
  }
  const points = a.points.filter(novel)
  const code = original.some(node => node.type === 'codeBlock' && plain(node).trim() === a.code.trim()) ? '' : a.code
  const summary = novel(a.summary) ? a.summary : ''
  const explanation = lines.includes(clean('AI 补充　' + a.explanation)) || !novel(a.explanation) ? '' : a.explanation
  const uncertain = lines.includes(clean('待核对　' + a.uncertain)) ? '' : a.uncertain
  const delta = { ...a, summary, points, code, explanation, uncertain }
  const extra = blocks(delta, imageId.slice(0, 4).toUpperCase())
  if (!summary) extra.shift()
  if (original.some(n => n.type === 'heading' && clean(plain(n)) === clean(a.heading))) {
    const index = extra.findIndex(n => n.type === 'heading')
    if (index !== -1) extra.splice(index, 1)
  }
  const quiz = [...old.quiz]
  for (const q of a.quiz) {
    if (quiz.length < 100 && !quiz.some(prev => clean(prev.question) === clean(q.question))) quiz.push(q)
  }
  const keep = original.length === 1 && original[0].type === 'paragraph' && !plain(original[0]) && extra.length ? [] : original
  return {
    title: old.title.trim() || a.title, folder: old.folder.trim() || a.folder,
    body: { type: 'doc', content: [...keep, ...extra] }, quiz,
  }
}

export function proposal(raw: string, choices: Candidate[], pinned: string | null): Plan | null {
  const a = parseAnalysis(raw,true)
  if (!a) return null
  const v: unknown = JSON.parse(raw.trim().replace(/^```(?:json)?\s*|\s*```$/gi, ''))
  if (!isRecord(v)) return null
  const selected = typeof v.match === 'number' && Number.isInteger(v.match) ? choices[v.match - 1] : undefined
  const same = choices.filter(n => key(n.title) === key(a.title) && (!studyFolders.includes(n.folder) || n.folder===a.folder))
  const target = pinned ? choices.find(n => n.id === pinned) : selected ?? same[0]
  const high = v.confidence === 'high' && !a.uncertain.trim()
  // An uncertain category must not stall a standalone capture or silently overwrite a different subject.
  if (!pinned && !target && v.match===0 && (v.relation==='review' || v.relation==='new' && !high)) {
    return {analysis:{...a,folder:pendingFolder},action:'new',target:null,revision:0,reason:'归入待定，保留原图供核对。'}
  }
  if (!pinned && target && studyFolders.includes(target.folder) && target.folder!==a.folder &&
      (v.relation==='merge' || v.relation==='duplicate')) {
    return {analysis:a,action:'review',target:null,revision:0,reason:'分类与候选笔记不同，请核对后另存或选择合并位置。'}
  }
  let action: Plan['action'] = 'review'
  if (target && v.relation === 'duplicate') action = 'duplicate'
  else if (high && v.relation === 'merge' && selected && selected.id === target?.id) action = 'merge'
  else if (high && v.relation === 'new' && v.match === 0 && !target && !pinned) action = 'new'
  if (pinned && target && high && v.relation === 'new' && v.match === 0) action = 'merge'
  const reason = textOK(v.reason, 200) ? v.reason : ''
  return { analysis: a, action, target: target?.id ?? null, revision: target?.revision ?? 0, reason }
}
