import { fireEvent, render, screen, within } from '@testing-library/react'
import { expect, it, vi } from 'vitest'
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

it('requires an answer before showing the Agent Loop solution and saves the grade on the same entry', async () => {
  const today = '2026-12-30'
  const snapshot = defaultPlan('2026-12-29')
  const lesson = { id: 'web:read', date: '2026-12-29', title: '手写 Agent Loop：模型与工具调用 · 理解',
    track: 'ai' as const, outcome: 'independent' as const, note: '', review: false, minutes: 30, recordedAt: 1, revision: 1 }
  let savedId = ''
  const request = vi.fn(async (path: string, init: RequestInit) => {
    if (path === '/api/admin/study-records') savedId = JSON.parse(String(init.body)).entry.id
    if (path === '/api/admin/desk-read') return Response.json({ owner: 7, data: { records: { order: [savedId, lesson.id].filter(Boolean), changes: [lesson] } } })
    return Response.json({ saved: Boolean(init.body) })
  })
  vi.stubGlobal('fetch', request)
  try {
    render(<StudyWorkspace owner={7} bank={[]} today={today} start="plan" initialPlan={{ snapshot, revision: 1 }}
      initialRecords={[lesson]} loadFailed={false} />)
    fireEvent.click(screen.getByRole('button', { name: /^开始自测 手写 Agent Loop/ }))
    const form = screen.getByRole('form', { name: '闭卷自测' })
    const answer = within(form).getByLabelText('我的回答')
    expect(answer).toBeRequired()
    expect(screen.queryByText(/class AgentLoop/)).toBeNull()
    fireEvent.change(answer, { target: { value: '   ' } })
    fireEvent.submit(form)
    expect(request.mock.calls.some(([path]) => path === '/api/admin/study-records')).toBe(false)
    fireEvent.change(answer, { target: { value: 'while (steps-- > 0) {}' } })
    fireEvent.submit(form)
    expect(await screen.findByText(/class AgentLoop/)).toBeInTheDocument()
    const writes = () => request.mock.calls.filter(([path]) => path === '/api/admin/study-records')
      .map(([, init]) => JSON.parse(String(init.body)))
    expect(writes()[0].entry.note).toContain('用 Java 手写')
    expect(writes()[0].entry.note).toContain('while (steps-- > 0)')
    fireEvent.click(screen.getByRole('button', { name: '独立完成' }))
    expect(await screen.findByText('自评已保存，复习计划已更新。')).toBeInTheDocument()
    expect(writes()[1]).toMatchObject({ type: 'update', id: writes()[0].entry.id, entry: { outcome: 'independent' } })
  } finally {
    vi.unstubAllGlobals()
  }
})

it('opens the project case in place and lists the timeout demo outside its scheduled day', () => {
  const today = '2026-12-30'
  const snapshot = defaultPlan(today)
  snapshot.days[today] = { ...defaultDay, focus: 'project' }
  render(<StudyWorkspace owner={7} bank={[]} today={today} start="plan" initialPlan={{ snapshot, revision: 1 }}
    initialRecords={[]} loadFailed={false} />)
  fireEvent.click(screen.getByRole('button', { name: '开始实践 请求入口与依赖' }))
  const editor = within(screen.getByRole('form', { name: '请求入口与依赖' }))
  expect(editor.getByText(/订单 A17 到哪了/)).toHaveFocus()
  expect(editor.getByText('面试追问')).toBeVisible()
  expect(editor.getByLabelText('实践记录（选填）')).toBeVisible()
  fireEvent.click(screen.getByText('项目实践 · 全部案例'))
  fireEvent.click(screen.getByText('超时与依赖故障', { selector: 'summary' }))
  fireEvent.click(screen.getByText(/查看 Java 17 示例/, { selector: 'summary' }))
  expect(screen.getByText(/class TimeoutDemo/)).toBeVisible()
})
