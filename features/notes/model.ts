import { studyFolder } from './categories'
import type { JSONContent } from '@tiptap/core'
import { isRecord } from '@/features/questions/model'

export type Quiz = { question: string; answer: string }
export type Draft = { title: string; folder: string; body: JSONContent; quiz: Quiz[] }
export type Saved = Draft & { id: string; revision: number; images: string[] }
export type Entry = Pick<Saved, 'id' | 'title' | 'folder'> & { updated: string; cover?:string; tags?:string[]; revision?:number }
export type Analysis = {
  title: string; folder: string; summary: string; heading: string; points: string[]
  code: string; explanation: string; uncertain: string; quiz: Quiz[]
}
export const blank = (): Saved => ({
  id: '', revision: 0, title: '', folder: '', body: { type: 'doc', content: [{ type: 'paragraph' }] }, quiz: [], images: [],
})
export const textOK = (v: unknown, limit: number): v is string => typeof v === 'string' && v.length <= limit && !v.includes('\0')
const present = (v: unknown, limit: number): v is string => textOK(v, limit) && !!v.trim()
const validQuiz = (v: unknown): v is Quiz[] => Array.isArray(v) && v.length <= 100 &&
  v.every(q => isRecord(q) && present(q.question, 500) && present(q.answer, 1600))

// Only persist schema nodes supported by this editor. No HTML, remote links or media nodes.
function validNode(v: unknown, depth = 0): boolean {
  if (!isRecord(v) || depth > 20 || typeof v.type !== 'string') return false
  if (depth === 0 ? v.type !== 'doc' : !['paragraph', 'text', 'heading', 'blockquote', 'bulletList', 'orderedList',
    'listItem', 'hardBreak', 'codeBlock', 'horizontalRule'].includes(v.type)) return false
  if (v.type === 'text' && (!textOK(v.text, 150000) || !v.text)) return false
  if (v.attrs !== undefined && (!isRecord(v.attrs) || !Object.values(v.attrs).every(a =>
    a === null || typeof a === 'number' || textOK(a, 80)))) return false
  if (v.marks !== undefined && (!Array.isArray(v.marks) || !v.marks.every(m => isRecord(m) &&
    typeof m.type === 'string' && ['bold', 'italic', 'code', 'strike', 'underline'].includes(m.type) && !m.attrs))) return false
  return (depth > 0 && v.content === undefined) || (Array.isArray(v.content) && v.content.every(n => validNode(n, depth + 1)))
}
export function isDraft(v: unknown): v is Draft {
  return isRecord(v) && textOK(v.title, 120) && textOK(v.folder, 60) && validNode(v.body) && validQuiz(v.quiz)
}

export function parseAnalysis(raw: string, classify=false): Analysis | null {
  try {
    const v: unknown = JSON.parse(raw.trim().replace(/^```(?:json)?\s*|\s*```$/gi, ''))
    if (!isRecord(v) || !present(v.title, 120) || !textOK(v.folder, 60) || !present(v.summary, 800) ||
      !textOK(v.heading, 120) || !Array.isArray(v.points) || v.points.length > 12 || !v.points.every(p => present(p, 1800)) ||
      !textOK(v.code, 16000) || !textOK(v.explanation, 3000) || !textOK(v.uncertain, 1000) || !validQuiz(v.quiz) ||
      v.quiz.length > 3) return null
    const analysis = { title: v.title.trim(), folder: v.folder.trim(), summary: v.summary, heading: v.heading,
      points: v.points, code: v.code, explanation: v.explanation, uncertain: v.uncertain, quiz: v.quiz }
    if(classify) analysis.folder=studyFolder(analysis,v.categoryConfidence)
    return analysis
  } catch { return null }
}

export const styles = ['智能整理', '讲透原理', '考点速记'] as const
export type Style = typeof styles[number]

const text = (value: string) => ({ type: 'text', text: value })
const paragraph = (value: string) => ({ type: 'paragraph', content: [text(value)] })
export function blocks(a: Analysis, source: string): JSONContent[] {
  const label = (value: string) => ({ ...text(value), marks: [{ type: 'bold' }] })
  const nodes: JSONContent[] = [{ type: 'blockquote', content: [
    { type: 'paragraph', content: [label('AI 提炼'), text('　图 ' + source)] }, paragraph(a.summary),
  ] }]
  if (a.points.length) {
    nodes.push({ type: 'heading', attrs: { level: 2 }, content: [text(a.heading || '核心概念')] },
      { type: 'bulletList', content: a.points.map(p => ({ type: 'listItem', content: [paragraph(p)] })) })
  }
  if (a.code.trim()) nodes.push({ type: 'codeBlock', content: [text(a.code)] })
  if (a.explanation.trim()) nodes.push({ type: 'paragraph', content: [label('AI 补充　'), text(a.explanation)] })
  if (a.uncertain.trim()) nodes.push({ type: 'paragraph', content: [label('待核对　'), text(a.uncertain)] })
  return nodes
}
