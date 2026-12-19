import { describe, expect, it, vi } from 'vitest'
import { samples } from '@/features/questions/examples'
import { candidates, draw } from '@/features/questions/draw'

describe('question practice', () => {
  it('filters by project and range and never includes an archived question', () => {
    const [a, b, c, d] = samples
    const pool = [
      { ...a, project: '', mistakes: 1, fav: false },
      { ...b, project: '笔记', mistakes: 2, fav: true },
      { ...c, project: '笔记', archived: true, mistakes: 3, fav: true },
      { ...d, project: '笔记', fav: false },
    ]
    expect(candidates(pool, '笔记', '全部')).toEqual([pool[1], pool[3]])
    expect(candidates(pool, '', '错题本')).toEqual(pool.slice(0, 2))
    expect(candidates(pool, '笔记', '错题本')).toEqual([pool[1]])
    expect(candidates(pool, '未分项目', '收藏')).toEqual([])
    expect(candidates(pool, '', '收藏')).toEqual([pool[1]])
  })

  it('draws without replacement, leaving the bank in its original order', () => {
    const before = [...samples]
    const random = vi.spyOn(Math, 'random').mockReturnValue(0.99)
    try {
      const cards = draw(samples, 5)
      expect(cards).toHaveLength(5)
      expect(cards[0]).toBe(before.at(-1))
      expect(new Set(cards).size).toBe(5)
      expect(new Set(draw(samples, 0))).toEqual(new Set(before))
      expect(draw(samples, 100)).toHaveLength(samples.length)
      expect(samples).toEqual(before)
    } finally { random.mockRestore() }
  })
})
