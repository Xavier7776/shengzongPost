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
  if (grade === 'again') return 10
  const day = 1440
  const next = grade === 'hard' ? Math.max(1, Math.round(previous / day * 0.6))
    : previous <= 10 ? 3 : Math.max(2, Math.round(previous / day * 2.3))
  return Math.min(180, next) * day
}
export function duration(minutes: number) {
  return minutes < 1440 ? minutes + ' 分钟' : minutes / 1440 + ' 天'
}
