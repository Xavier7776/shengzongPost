import { planner } from '@/shared/rust/planner'
import type { Question } from './model'

export type Scope = '全部' | '收藏' | '错题本'

export function candidates(pool: Question[], project: string, scope: Scope) {
  const indices = planner<number[]>('practice.candidates', {
    pool: pool.map(({ archived, project, fav, mistakes }) => ({ archived, project, fav, mistakes })),
    project, scope,
  })
  return indices.map(i => pool[i])
}

export function draw(pool: Question[], limit: number) {
  const size = pool.length
  const count = limit ? Math.min(limit, size) : size
  const samples = Array.from({ length: count }, () => Math.random())
  return planner<number[]>('practice.draw', { size, samples }).map(i => pool[i])
}
