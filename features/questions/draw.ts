import type { Question } from './model'

export type Scope = '全部' | '收藏' | '错题本'

export function candidates(pool: Question[], project: string, scope: Scope) {
  return pool.filter(t => !t.archived &&
    (!project || (t.project || '未分项目') === project) &&
    (scope === '全部' || (scope === '收藏' ? t.fav : t.mistakes > 0)))
}

export function draw(pool: Question[], limit: number) {
  const cards = [...pool]
  const size = limit ? Math.min(limit, cards.length) : cards.length
  for (let i = 0; i < size; i++) {
    const j = i + Math.floor(Math.random() * (cards.length - i))
    const card = cards[i]
    cards[i] = cards[j]
    cards[j] = card
  }
  return cards.slice(0, size)
}
