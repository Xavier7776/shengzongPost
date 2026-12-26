import { describe, expect, it } from 'vitest'
import { subjects, total } from '@/app/exams/subjects'

describe('Public practice room', () => {
  it('keeps only the approved sample counts and distinct storefront destinations', () => {
    expect(subjects.map(s => s.q.length)).toEqual([12, 12, 10, 12, 10, 10, 12, 10])
    expect(total).toBe(88)
    expect(new Set(subjects.map(s => s.url)).size).toBe(8)
    expect(new Set(subjects.map(s => s.path)).size).toBe(8)
    expect(JSON.stringify(subjects)).not.toMatch(/pan\.baidu|提取码|\.zip|file:\/\//i)
  })
  it.each(subjects)('$id has a valid public lesson and no full download', item => {
    expect(item.topic).toBeTruthy()
    expect(item.url).toMatch(/^https:\/\/mbd\.pub\/o\/bread\/[A-Za-z0-9=_-]+$/)
    expect(item.q.length).toBeLessThan(item.full)
    for (const q of item.q) {
      expect(Object.keys(q).sort()).toEqual(['answer', 'domain', 'options', 'stem', 'why'])
      expect(Object.keys(q.options)).toEqual(['A', 'B', 'C', 'D'])
      expect(Object.keys(q.options)).toContain(q.answer)
      expect(q.why.trim()).not.toBe('')
    }
  })
})
