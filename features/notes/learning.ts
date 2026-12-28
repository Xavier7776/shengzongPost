import { planner } from '@/shared/rust/planner'
import type { Quiz } from './model'

export type Reference = { id: string; title: string; quote: string }
export type Answer = { answer: string; sources: Reference[] }
export type Relation = { id: string; title: string; reason: string }
export type Links = { linked: Relation[]; related: Relation[] }
export type Grade = 'again' | 'hard' | 'good'
export type Card = Quiz & { key: string; id: string; title: string; attempts: number; minutes: number; due: number }
export type Deck = { cards: Card[]; total: number; due: number; next: number | null }
export const grades = { again: '忘了', hard: '模糊', good: '掌握' } as const

export function interval(previous: number, grade: Grade) {
  return planner<number>('review.interval',{previous,grade})
}
export function duration(minutes: number) {
  return minutes < 1440 ? minutes + ' 分钟' : minutes / 1440 + ' 天'
}
