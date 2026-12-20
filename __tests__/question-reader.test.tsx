import { fireEvent, render, screen, within } from '@testing-library/react'
import { beforeEach, expect, it, vi } from 'vitest'
import QuestionBank from '@/features/questions/QuestionBank'
import { samples } from './fixtures/questions'

const click = (name: string) => fireEvent.click(screen.getByRole('button', { name }))
beforeEach(() => {
  localStorage.clear()
  HTMLElement.prototype.scrollIntoView = vi.fn()
})

it('hides the answer on entry, after navigation, when returning and after a layout change', () => {
  render(<QuestionBank owner={7} initial={samples.slice(0, 2)} startPractice={false} />)
  expect(screen.queryByText('Answer 0')).toBeNull()
  click('查看答案')
  expect(screen.getByText('Answer 0')).toBeVisible()
  click('下一题')
  expect(screen.queryByText('Answer 1')).toBeNull()
  click('上一题')
  expect(screen.queryByText('Answer 0')).toBeNull()
  click('查看答案')
  click('列表')
  expect(screen.queryByText('Answer 0')).toBeNull()
  click('卡片')
  expect(screen.queryByText('Answer 0')).toBeNull()
})

it('renders private diagrams in the answer only when requested, with remaining images at the end', () => {
  const item = { ...samples[0], a: '推导\n\n![图 2](attachment:2)\n\n结论', aCount: 2 }
  render(<QuestionBank owner={7} initial={[item]} startPractice={false} />)
  expect(screen.queryByRole('img')).toBeNull()
  click('查看答案')
  const images = within(screen.getByRole('article')).getAllByRole('img')
  expect(images).toHaveLength(2)
  expect(images[0].getAttribute('src')).toContain('&side=a&index=1')
  expect(images[1].getAttribute('src')).toContain('&side=a&index=0')
  click('收起答案')
  expect(screen.queryByRole('img')).toBeNull()
})

it('filters by publication day and chapter, conceals answers and carries the selection into practice', () => {
  const initial = samples.slice(0, 4).map((t, i) => ({
    ...t, project: '论文答辩', c: i === 1 ? '乙' : '甲', archived: false, createdDay: '2026-12-29',
    a: ['**第 01 期 · 12 月 7 日 · A**', '**第 01 期 · 12 月 7 日 · B**', '**第 30 期 · 2027 年 1 月 5 日 · C**', 'D'][i],
  }))
  render(<QuestionBank owner={7} initial={initial} startPractice={false} />)
  const filter = screen.getByLabelText('按答辩日期和期次筛选')
  expect(within(filter).getAllByRole('option').map(o => o.textContent)).toEqual([
    '答辩日期 · 全部期次', '2027-01-05 · 第 030 期', '2026-12-29 · 专项', '2026-12-07 · 第 001 期',
  ])
  click('查看答案')
  fireEvent.change(filter, { target: { value: '2026-12-07 · 第 001 期' } })
  expect(screen.getByRole('button', { name: '查看答案' })).toBeVisible()
  expect(screen.getByText('全部 2')).toBeVisible()
  fireEvent.change(screen.getByLabelText('按分类筛选'), { target: { value: '乙' } })
  expect(screen.getByText('全部 1')).toBeVisible()
  click('刷题模式')
  expect(screen.getByText('本轮随机抽取 1 道题')).toBeVisible()
  click('开始刷题')
  expect(screen.getByText('论文答辩 · 乙 · 2026-12-07 · 第 001 期')).toBeVisible()
})
