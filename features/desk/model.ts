import type { Entry, Saved } from '../notes/model'
import type { Question } from '../questions/model'
import type { PlannedTask } from '../study-plan/planner'
import { focusLabels } from '../study-plan/model'

export const labels = {
  home:'工作台首页', plan:'学习计划', records:'学习记录', nightly:'晚间复盘',
  notes:'我的笔记', graph:'知识图谱', path:'学习路径', capture:'截图整理',
  bank:'我的题库', practice:'刷题练习', mistakes:'错题本', exams:'模拟考试',
  experiments:'实验结果对比', guide:'嵌入式学习指南', settings:'工作台设置',
}
export type View = keyof typeof labels
export const parseView = (value?: string | null): View =>
  value && Object.hasOwn(labels, value) ? value as View : 'home'
export type Target = { view: View; id?: string; action?: 'create' | 'review' | 'library' | 'overview'; quote?: string }
export type Go = (view:View, data?:Omit<Target,'view'>) => void
export const notesViews: View[] = ['notes','graph','path','capture']
export const bankViews: View[] = ['bank','practice','mistakes']
export type NotesBridge = {
  active: boolean; target: Target; setEntries: (rows:Entry[])=>void; current:(id:string)=>void
  refresh:()=>void; add:(note:Saved, text:string, index?:number)=>void
  go:Go; linked:(id:string)=>Question[]
}
export type BankBridge = {
  active:boolean; target:Target; go:Go; grade:(correct:boolean)=>void
  link:(item:Question)=>void; linked:(id:string)=>Entry|undefined; current:(title:string)=>void
  task?: PlannedTask; clearTask:()=>void
}

export function related(pool: Question[], task: PlannedTask) {
  const terms = task.title.toLowerCase().replace(/(新学|练习|复习|理解|验证|基础|实践)/g,'')
    .match(/[a-z][a-z0-9+#]*|[\u4e00-\u9fff]{2,}/g) ?? []
  const field = focusLabels[task.track].toLowerCase().split(/[ 与]/).filter(s=>s.length>1)
  return pool.filter(q=>{
    if (q.archived) return false
    const text = [q.c,q.project,q.q].join(' ').toLowerCase()
    return terms.some(t=>text.includes(t)) || (task.track!=='balanced' && field.some(t=>text.includes(t)))
  })
}

export function practiceKey(owner:number, day:string) { return 'zhiyu.round.v1.'+owner+'.'+day }
export function practiceStats(key:string) {
  try {
    const value = JSON.parse(localStorage.getItem(key) || 'null')
    if (value && Number.isSafeInteger(value.count) && Number.isSafeInteger(value.correct)
      && value.correct >= 0 && value.count >= value.correct) return {count:Number(value.count),correct:Number(value.correct)}
  } catch { /* Storage is optional. */ }
  return {count:0,correct:0}
}
