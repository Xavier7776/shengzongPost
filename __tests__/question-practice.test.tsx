import { fireEvent, render, screen } from '@testing-library/react'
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
  expect((await screen.findByRole('alert')).textContent).toBe('保存失败')
  click('答错了')
  await screen.findByText('本轮完成')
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
