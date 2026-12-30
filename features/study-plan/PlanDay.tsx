import { RecordedProject } from './ProjectGuide'
import quizzes from '@/native/assets/article-quizzes.json'
import { ArrowUpRight, Check, Pause, PencilLine, Play, Braces, Cpu, Layers, Network, Sparkles, ListTodo, CalendarDays, CircleCheck, Trophy, Sunrise } from 'lucide-react'
import type { ReactNode } from 'react'
import { button } from '@/features/study-records/RecordEditor'
import { outcomes } from '@/features/study-records/model'
import { focusLabels, type DayOverride } from './model'
import { View } from '@/shared/rust/View'
import { shortDate, weekdayLabel } from './PlanCalendar'
import type { PlannedDay, PlannedTask } from './planner'
import { embeddedIntroResource } from './embedded-guide'

const trackIcons = {
  algorithm: [Network, 'text-violet-600'], backend: [Braces, 'text-sky-600'],
  hardware: [Cpu, 'text-emerald-600'], project: [Layers, 'text-amber-600'],
  ai: [Sparkles, 'text-indigo-600'], balanced: [ListTodo, 'text-slate-600'],
} as const

export default function PlanDay({ schedule, justSaved, practice, date, today, day, options, busy, canRecord, editing, activeTaskId, earlyTask, onEdit, onTogglePause, onRecord, editor }: {
  schedule: ReadonlyMap<string, PlannedDay>
  justSaved?: string
  practice: (task: PlannedTask) => void
  date: string
  today: string
  day: PlannedDay
  options: DayOverride
  busy: boolean
  canRecord: boolean
  editing: boolean
  activeTaskId?: string
  earlyTask?: { id: string; planDate: string }
  onEdit: () => void
  onTogglePause: () => void
  onRecord: (task: PlannedTask, planDate?: string) => void
  editor?: ReactNode
}) {
  const slots: Record<string, ReactNode> = {
    editor, upcoming: <CalendarDays aria-hidden="true"/>, calendar: <CalendarDays aria-hidden="true"/>, finished: <CircleCheck aria-hidden="true"/>, trophy: <Trophy aria-hidden="true"/>, sunrise: <Sunrise aria-hidden="true"/>,
    play: <Play className="size-3.5" aria-hidden="true" />,
    pause: <Pause className="size-3.5" aria-hidden="true" />,
    edit: <PencilLine className="size-3.5" aria-hidden="true" />,
    check: <Check className="mt-0.5 size-4 shrink-0 text-blue-700" aria-hidden="true" />,
    external: <ArrowUpRight className="hidden sm:inline size-3.5 align-[-0.125em] text-slate-500" aria-hidden="true" />,
  }
  const tasks = day.tasks.map((task, i) => {
    const [Icon, color] = trackIcons[task.track]
    slots['track' + i] = <Icon className={'size-4 ' + color} aria-hidden="true" />
    const href = task.url && !task.url.startsWith('#') ? task.url : embeddedIntroResource(task.id)?.url
    return { ...task, subject: focusLabels[task.track], href }
  })
  day.completed.forEach((entry, index) => {
    slots['completed-' + index] = <div data-feedback><RecordedProject title={entry.title} /><p>{entry.note || '这次没有填写笔记。'}</p></div>
  })
  return <View view="ui.day" slots={slots} state={{
    stage: day.stage?.title, justSaved,
    upcoming: Array.from(schedule, ([key, next]) => ({
      date: key, label: shortDate(key), weekday: weekdayLabel(key),
      started: Boolean(next.stage), paused: next.paused, rest: next.sundayRest || next.budget === 0,
      active: key === earlyTask?.planDate ? next.tasks.findIndex(t => t.id === earlyTask.id) : undefined,
      done: next.completed.map(entry => entry.title),
      tasks: next.tasks.map(({ id, title, track, minutes, review, deferred }) => ({
        id, title, track, minutes, review, deferred, question: quizzes[id as keyof typeof quizzes]?.questions[0][0],
      })),
    })).slice(1),
    date, today, label: shortDate(date) + ' · ' + weekdayLabel(date), started: Boolean(day.stage),
    budget: day.budget, paused: day.paused, sundayRest: day.sundayRest, spent: day.spent, dueCount: day.dueCount,
    busy, canRecord, editing, active: activeTaskId, extra: options.extra, button, tasks,
    completed: day.completed.map(({ id, title, outcome, track, minutes }) => ({ id, title, track, minutes, result: outcomes[outcome] })),
  }} onAction={action => {
    if (action === 'pause') return onTogglePause()
    if (action === 'edit') return onEdit()
    const [type, index, planDate] = action.split('/')
    if (type === 'early') {
      const future = schedule.get(planDate)?.tasks[Number(index)]
      if (future) onRecord(future, planDate)
      return
    }
    const task = day.tasks[Number(index)]
    if (type === 'practice') practice(task)
    if (type === 'record') onRecord(task)
  }} />
}
