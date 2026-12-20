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
