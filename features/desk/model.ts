import type { ReactNode } from 'react'
import type { Entry, Saved } from '../notes/model'
import type { Question } from '../questions/model'
import type { PlannedTask } from '../study-plan/planner'
import { focusLabels } from '../study-plan/model'

export const labels = {home:'今日任务', notes:'笔记', practice:'刷题', bank:'题库', mistakes:'错题本'}
export type View = keyof typeof labels
export const parseView = (value?: string | null): View =>
  value && Object.hasOwn(labels, value) ? value as View : 'home'
export type Target = { view:View; id?:string; task?:boolean }
export type Go = (view:View, data?:Omit<Target,'view'>) => void
export const bankViews: View[] = ['bank','practice','mistakes']
export type NotesBridge = {
  active: boolean; target: Target; setEntries: (rows:Entry[])=>void
  add:(note:Saved, text:string, index?:number)=>void
  go:Go; linked:(id:string)=>Question[]
}
export type BankBridge = {
  active:boolean; target:Target; go:Go; grade:(question:Question,correct:boolean)=>void
  link:(item:Question)=>void; linked:(id:string)=>{id:string;title?:string}|undefined; summary:ReactNode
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
