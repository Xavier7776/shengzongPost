import { act, fireEvent, render, screen, within } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import FocusTimer from '@/shared/ui/FocusTimer'

afterEach(() => {
  vi.useRealTimers()
  localStorage.clear()
  vi.restoreAllMocks()
})

it('resumes the same countdown in notes, including time away, and persists pauses and resets', () => {
  vi.useFakeTimers()
  const study = render(<FocusTimer/>)
  const dialog = study.container.querySelector('dialog')!
  dialog.showModal = () => dialog.setAttribute('open', '')
  fireEvent.click(screen.getByRole('button', { name: '开始专注' }))
  expect(within(dialog).getByRole('timer')).toHaveTextContent('30:00')
  study.unmount()
  vi.advanceTimersByTime(64000)
  const notes = render(<FocusTimer compact/>)
  const next = notes.container.querySelector('dialog')!
  next.showModal = () => next.setAttribute('open', '')
  fireEvent.click(screen.getByRole('button', { name: '窗景专注 28:56' }))
  fireEvent.click(screen.getByRole('button', { name: '暂停' }))
  act(() => vi.advanceTimersByTime(120000))
  expect(screen.getByRole('timer')).toHaveTextContent('28:56')
  fireEvent.click(screen.getByRole('button', { name: '继续专注' }))
  act(() => vi.advanceTimersByTime(1736000))
  expect(screen.getByRole('timer')).toHaveTextContent('00:00')
  expect(screen.getByRole('status')).toHaveTextContent('专注完成')
  fireEvent.change(screen.getByLabelText('专注时长'), { target: { value: '15' } })
  fireEvent.click(screen.getByRole('button', { name: '开始专注' }))
  act(() => vi.advanceTimersByTime(2000))
  expect(screen.getByRole('timer')).toHaveTextContent('14:58')
  fireEvent.click(screen.getByTitle('重置计时'))
  notes.unmount()
  render(<FocusTimer/>)
  expect(screen.getByRole('timer')).toHaveTextContent('15:00')
})

it('ignores invalid local preferences and accepts changes from another tab', () => {
  const key = 'mindstack.focus.v1'
  localStorage.setItem(key, '{"minutes":-1}')
  render(<FocusTimer compact/>)
  expect(screen.getByRole('button')).toHaveTextContent('30:00')
  localStorage.setItem(key, JSON.stringify({ minutes: 25, seconds: 721, end: 0 }))
  act(() => window.dispatchEvent(new StorageEvent('storage', { key })))
  expect(screen.getByRole('button')).toHaveTextContent('12:01')
})
