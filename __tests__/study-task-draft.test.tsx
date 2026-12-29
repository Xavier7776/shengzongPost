import { fireEvent, render, screen, within } from '@testing-library/react'
import { expect, it } from 'vitest'
import StudyWorkspace from '@/features/study-plan/StudyWorkspace'
import { defaultDay, defaultPlan } from '@/features/study-plan/model'

it('keeps unfinished fields with their task until explicitly cancelled', () => {
  const today = '2026-11-23'
  render(<StudyWorkspace owner={7} bank={[]} start="plan" today={today} initialPlan={{ snapshot: defaultPlan(today), revision: 0 }}
    initialRecords={[]} loadFailed={false} />)
  const tasks = () => screen.getAllByRole('button', { name: /^记录 / })
  const editor = () => within(screen.getByRole('form', { name: '新增记录' }))
  fireEvent.click(tasks()[0])
  fireEvent.change(editor().getByLabelText('笔记（选填）'), { target: { value: '保留思路' } })
  fireEvent.change(editor().getByLabelText('学习结果'), { target: { value: 'hinted' } })
  fireEvent.change(editor().getByLabelText('用时（分钟）'), { target: { value: '' } })
  fireEvent.change(editor().getByLabelText('日期'), { target: { value: '2026-11-22' } })
  fireEvent.click(screen.getByRole('button', { name: '笔记' }))
  fireEvent.click(screen.getByRole('button', { name: '今日任务' }))
  fireEvent.click(tasks()[1])
  expect(editor().getByLabelText('笔记（选填）')).toHaveValue('')
  fireEvent.click(tasks()[0])
  expect(editor().getByLabelText('日期')).toHaveValue('2026-11-22')
  expect(editor().getByLabelText('笔记（选填）')).toHaveValue('保留思路')
  expect(editor().getByLabelText('学习结果')).toHaveValue('hinted')
  expect(editor().getByLabelText('用时（分钟）')).toHaveValue(null)
  fireEvent.click(editor().getByRole('button', { name: '取消' }))
  fireEvent.click(tasks()[0])
  expect(editor().getByLabelText('笔记（选填）')).toHaveValue('')
  expect(editor().getByLabelText('日期')).toHaveValue(today)
})

it('opens tomorrow’s tasks against their scheduled date and keeps them separate from today', () => {
  const today = '2026-11-23'
  render(<StudyWorkspace owner={7} bank={[]} start="plan" today={today} initialPlan={{ snapshot: defaultPlan(today), revision: 0 }}
    initialRecords={[]} loadFailed={false} />)
  const task = screen.getAllByRole('button', { name: /^提前完成 / })[0]
  fireEvent.click(task)
  const editor = within(screen.getByRole('form', { name: '提前完成任务' }))
  expect(editor.getByLabelText('日期')).toHaveValue('2026-11-24')
  expect(editor.getByLabelText('日期')).toHaveAttribute('readonly')
  expect(editor.getByRole('link', { name: '打开题目' })).toHaveAttribute('href', expect.stringContaining('leetcode.cn'))
  fireEvent.click(editor.getByRole('button', { name: '取消' }))
  expect(task).toHaveAttribute('aria-expanded', 'false')
})

it('keeps identical tasks on all three dates separate across the new year', () => {
  const today = '2026-12-29'
  const dates = ['2026-12-30', '2026-12-31', '2027-01-01']
  const snapshot = defaultPlan(today)
  for (const date of dates) snapshot.days[date] = { ...defaultDay, extra: { title: '整理资料', minutes: 30 } }
  render(<StudyWorkspace owner={7} bank={[]} start="plan" today={today} initialPlan={{ snapshot, revision: 1 }}
    initialRecords={[]} loadFailed={false} />)
  const tasks = screen.getAllByRole('button', { name: /^提前完成 .*整理资料/ })
  expect(tasks).toHaveLength(3)
  const editor = () => within(screen.getByRole('form', { name: '提前完成任务' }))
  for (const [i, task] of tasks.entries()) {
    fireEvent.click(task)
    expect(editor().getByLabelText('日期')).toHaveValue(dates[i])
    const note = editor().getByLabelText('笔记（选填）')
    expect(note).toHaveValue('')
    fireEvent.change(note, { target: { value: dates[i] } })
  }
  fireEvent.click(tasks[1])
  expect(editor().getByLabelText('笔记（选填）')).toHaveValue(dates[1])
})
