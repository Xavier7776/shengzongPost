import { act, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import Practice from '@/features/questions/Practice'
import { samples } from '@/features/questions/examples'

afterEach(() => vi.unstubAllGlobals())

it('conceals text and image answers, waits for a saved mistake and reuses its new revision on retry', async () => {
  vi.stubGlobal('scrollTo', vi.fn())
  const card = { ...samples[0], revision: 1, aCount: 1 }
  const saved = { ...card, revision: 2, mistakes: 1 }
  const record = vi.fn().mockRejectedValueOnce(new Error('保存失败')).mockResolvedValue(saved)
  render(<Practice pool={[card]} initialProject="" initialScope="全部" record={record} zoom={vi.fn()} leave={vi.fn()} />)
  const click = (name: string) => fireEvent.click(screen.getByRole('button', { name }))
  click('开始刷题')
  expect(screen.queryByText(card.a)).toBeNull()
  expect(screen.queryByAltText('答案配图 1')).toBeNull()
  expect(screen.queryByText('答错了')).toBeNull()
  click('查看答案')
  expect(screen.getByText(card.a)).toBeTruthy()
  expect(screen.getByAltText('答案配图 1').getAttribute('src')).toContain('revision=1')
  click('答错了')
  expect((await screen.findByRole('alert')).textContent).toContain('保存失败')
  expect(screen.queryByText('本轮答错的题目已记入错题本。')).toBeNull()
  click('重试保存')
  await screen.findByText('本轮答错的题目已记入错题本。')
  click('重练本轮错题')
  expect(screen.queryByText(card.a)).toBeNull()
  expect(screen.queryByAltText('答案配图 1')).toBeNull()
  click('查看答案')
  expect(screen.getByAltText('答案配图 1').getAttribute('src')).toContain('revision=2')
  click('答对了')
  await screen.findByText('本轮完成')
  expect(record).toHaveBeenCalledTimes(2)
  expect(screen.queryByText('重练本轮错题')).toBeNull()
})

it('advances before the network responds and handles out-of-order saves without losing progress', async () => {
  vi.stubGlobal('scrollTo', vi.fn())
  const pool = samples.slice(0, 3)
  const finish: (() => void)[] = []
  const record = vi.fn((item: typeof pool[number]) => new Promise<typeof item>(resolve => {
    finish.push(() => resolve({ ...item, mistakes: 1, revision: 1 }))
  }))
  render(<Practice pool={pool} initialProject="" initialScope="全部" record={record} zoom={vi.fn()} leave={vi.fn()} />)
  const click = (name: string) => fireEvent.click(screen.getByRole('button', { name }))
  click('开始刷题')
  for (let i = 1; i <= 2; i++) {
    click('查看答案')
    click('答错了')
    expect(screen.getByText('第 ' + (i + 1) + ' / 3 题')).toBeTruthy()
    expect(screen.queryByText('参考答案')).toBeNull()
  }
  click('查看答案')
  await act(async () => finish[1]())
  click('答对了')
  expect(screen.getByText('本轮完成')).toBeTruthy()
  expect(screen.getByRole('button', { name: '重练本轮错题' }).hasAttribute('disabled')).toBe(true)
  await act(async () => finish[0]())
  expect(screen.getByText('本轮答错的题目已记入错题本。')).toBeTruthy()
  click('重练本轮错题')
  expect(screen.getByText('第 1 / 2 题')).toBeTruthy()
  expect(record).toHaveBeenCalledTimes(2)
})
