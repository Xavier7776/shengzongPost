import type { Answer, Card, Deck } from './learning'
import { isRecord } from '@/features/questions/model'
import { textOK } from './model'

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
  return isRecord(value) && typeof value.goal === 'number' && Number.isInteger(value.goal) &&
    value.goal >= 1 && value.goal <= 100 && typeof value.newLimit === 'number' &&
    Number.isInteger(value.newLimit) && value.newLimit >= 0 && value.newLimit <= value.goal &&
    textOK(value.focus,60) && typeof value.weakFirst === 'boolean'
}

export const day = 86400000
export const dayStart = (time:number) => Math.floor((time+8*3600000)/day)*day-8*3600000

// Each card counts once per day. A ten-minute retry still appears after the goal is met.
export function schedule(cards:PlanCard[], settings:Settings, seen:Set<string>, introduced:number,
  now:number, unlimited:boolean): Today {
  const start = dayStart(now)
  const completed = seen.size
  const {goal,newLimit,weakFirst,focus} = settings
  const remaining = Math.max(0, goal-completed)
  const order = (card:PlanCard) => (weakFirst && card.weak ? 2:0) + (focus && card.folder===focus ? 1:0)
  const waiting = cards.slice().sort((a,b) => Number(!a.attempts)-Number(!b.attempts) ||
    order(b)-order(a) || a.due-b.due)
  const today:PlanCard[] = []
  let slots = remaining, fresh = Math.max(0,newLimit-introduced)
  const backlog:PlanCard[] = []
  let next:number|null = null
  for (const card of waiting) {
    if (card.due > now) {
      next = Math.min(next ?? Infinity,card.due)
      backlog.push(card)
      continue
    }
    const retry = seen.has(card.id + card.key)
    if (retry || (slots > 0 && (card.attempts || fresh > 0))) {
      today.push(card)
      if (!retry) slots--
      if (!card.attempts) fresh--
    } else backlog.push(card)
  }
  // Forecast each pending card's next appearance once, carrying excess work forward.
  let later = 0
  const future = backlog.filter(card => {
    if (card.due <= now || card.due >= start+day) return true
    const retry = seen.has(card.id+card.key)
    if (!retry && slots <= 0) return true
    if (!retry) slots--
    later++
    return false
  })
  const forecast = [today.length+later]
  const booked = new Set<PlanCard>()
  for (let d=1; d<7; d++) {
    let count = 0, added = 0
    for (const card of future) {
      if (count===goal) break
      if (booked.has(card) || card.due >= start+(d+1)*day || (!card.attempts && added>=newLimit)) continue
      if (!card.attempts) added++
      booked.add(card)
      count++
    }
    forecast.push(count)
  }
  const all = waiting.filter(card => card.due<=now)
  const queue = unlimited ? all : today
  return { cards:queue.slice(0,20), total:cards.length, due:queue.length, next, settings, completed, introduced,
    remaining, forecast, missed:all.length-today.length, reset:start+day }
}
