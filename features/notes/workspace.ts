import type { Answer, Card, Deck } from './learning'
import { planner } from '@/shared/rust/planner'

export const scopes = { all:'全部笔记', one:'当前笔记', linked:'当前及关联笔记' }
export type Scope = keyof typeof scopes
export type Thread = { id:string; title:string; scope:Scope; anchor:string | null; turns:number; updated:string }
export type Turn = Answer & { question:string; seq:number; created:string }
export type Conversation = Thread & { messages:Turn[] }
export type Edge = { a:string; b:string }
export type Settings = { goal:number; newLimit:number; focus:string; weakFirst:boolean }
export type PlanCard = Card & { folder:string; weak:boolean }
export type Today = Deck & {
  cards:PlanCard[]
  settings:Settings; completed:number; introduced:number; remaining:number
  forecast:number[]; missed:number; reset:number
}
export const defaults: Settings = {goal:10,newLimit:5,focus:'',weakFirst:true}
export function validSettings(value:unknown):value is Settings {
  try { return planner<boolean>('review.settings',value) }
  catch { return false }
}

export const day = 86400000
export const dayStart = (time:number) => Math.floor((time+8*3600000)/day)*day-8*3600000

// Each card counts once per day. A ten-minute retry still appears after the goal is met.
export function schedule(cards:PlanCard[], settings:Settings, seen:Set<string>, introduced:number,
  now:number, unlimited:boolean): Today {
  // Answers and thumbnails stay out of the scheduling payload.
  type Queue = Pick<Today,'due'|'next'|'remaining'|'forecast'|'missed'|'reset'> & { indices:number[] }
  const {indices,...queue}=planner<Queue>('review.schedule',{
    cards:cards.map(({id,key,folder,attempts,due,weak})=>({folder,attempts,due,weak,retry:seen.has(id+key)})),
    settings,completed:seen.size,introduced,now,unlimited,
  })
  return {...queue,cards:indices.map(i=>cards[i]),settings,completed:seen.size,introduced,total:cards.length}
}
