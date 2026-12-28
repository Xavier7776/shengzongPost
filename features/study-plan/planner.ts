import { createRuntime } from '@/shared/rust/runtime'
import binary from '@/rust/pkg/planner.json'
import { studyPilotTitles } from '@/features/study-records/study-pilot-titles'
import type { SavedEntry } from '@/features/study-records/model'
import { algorithms, sourceLinks, stages } from './curriculum'
import { addMonths, type DayOverride, type DeferredTask, type Focus, type StudyPlan } from './model'

type Track = Exclude<Focus, 'balanced' | 'ai'>
type Unit = { id: string; title: string; track: Track; phase: number; minutes: number; reviewable: boolean; url?: string }
export type PlannedTask = { id: string; title: string; minutes: number; track: Focus; review: boolean; practice?: boolean; url?: string; deferred?: true }
export type PlannedDay = {
  stage: (typeof stages)[number] | null
  budget: number
  sundayRest: boolean
  paused: boolean
  spent: number
  dueCount: number
  tasks: PlannedTask[]
  completed: SavedEntry[]
}
const foundations = [1, 206, 3, 102, 33, 198, 49, 128, 283, 11, 15, 438, 560, 239, 76, 53, 56, 189, 238, 41]
const projects = [[1], [6, 4], [7, 2, 5], [11, 3], [8, 9, 10], [12]]
const secondTopics = new Set(['普通数组', '矩阵', '链表', '二叉树'])
const thirdTopics = new Set(['图论', '回溯', '二分查找', '栈', '堆'])
const aiTopics = new Set(['java-23', 'java-27', 'project-8', 'project-9'])
const isAiUnit = (unit: Unit) => aiTopics.has(unit.id.match(/^java-\d+/)?.[0] ?? unit.id)
const prerequisites: Partial<Record<string, string[]>> = {
  'hw-18': ['hw-9', 'hw-11'],
  'hw-19': ['hw-9', 'hw-11', 'hw-16', 'hw-17'],
  'hw-20': ['hw-9', 'hw-11', 'hw-16', 'hw-17', 'hw-19'],
  'hw-21': ['hw-9', 'hw-11', 'hw-16', 'hw-17', 'hw-20'],
  'hw-22': ['hw-16'],
  'hw-24': ['hw-16', 'hw-23'],
}

const lesson = (id: string, track: Track, phase: number, minutes: number, reviewable: boolean, url = sourceLinks[id]): Unit =>
  ({ id, title: studyPilotTitles[id] ?? id, track, phase, minutes, reviewable, url })

const titleStages = [['read', '理解'], ['lab', '验证'], ['recall', '复述']] as const
const findPhase = (number: number, boundaries: number[]) => boundaries.findIndex(max => number <= max) + 1
const algorithmOrder = (id: number) => foundations.includes(id) ? foundations.indexOf(id) : foundations.length
const catalog: Unit[] = [
  ...[...algorithms].sort(([a], [b]) => algorithmOrder(a) - algorithmOrder(b)).map(([number, slug, topic]) =>
    lesson('lc-' + number, 'algorithm', foundations.includes(number) ? 1 : secondTopics.has(topic) ? 2 : thirdTopics.has(topic) ? 3 : 4,
      30, true, 'https://leetcode.cn/problems/' + slug + '/')),
  ...Array.from({ length: 27 }, (_, index) => {
    const number = index + 1
    const base = lesson('java-' + number, 'backend', findPhase(number, [6, 14, 19, 22, 24, 27]), 30, true)
    return number > 24 ? [base] : titleStages.map(([suffix, label]) => ({
      ...base, id: base.id + '-' + suffix, title: base.title + ' · ' + label, reviewable: suffix === 'recall',
    }))
  }).flat(),
  ...projects.flatMap((group, i) => group.map(number => lesson('project-' + number, 'project', i + 1, 45, false))),
  ...Array.from({ length: 24 }, (_, index) => {
    const number = index + 1
    return lesson('hw-' + number, 'hardware', findPhase(number, [6, 9, 14, 17, 22, 24]), 60, false)
  }),
]

const byId = new Map(catalog.map(unit => [unit.id, unit]))
const planner = createRuntime(binary.wasm)
const lessons = catalog.map(({ id, title, track, phase, minutes, reviewable }, i) => ({
  id, title, track, phase, minutes, reviewable, ai: isAiUnit(catalog[i]), requires: prerequisites[id] ?? [],
}))
type Projection = Omit<PlannedDay, 'stage' | 'completed'> & { stage: number; completed: number[] }

export function getPlanStage(startDate: string, date: string) {
  if (date < startDate) return null
  return stages.find(s => date < addMonths(startDate, s.month)) ?? stages[stages.length - 1]
}

export function planDay(plan: StudyPlan, date: string, records: readonly SavedEntry[]) {
  return planSchedule(plan, date, date, date, records).get(date)!
}

export function deferDay(day: PlannedDay, options: DayOverride): DeferredTask[] {
  const tasks = day.tasks.filter(task => !task.review && !task.deferred).map(task => ({
    id: task.id, minutes: task.minutes,
    ...(task.practice && { practice: true as const }), ...(task.id === 'custom' && { title: task.title }),
  }))
  if (options.extra && !tasks.some(task => task.id === 'custom') && !day.completed.some(entry => entry.title === options.extra?.title)) {
    tasks.unshift({ ...options.extra, id: 'custom' })
  }
  return tasks
}

export function planSchedule(plan: StudyPlan, first: string, last: string, today: string, records: readonly SavedEntry[]) {
  // Pass only scheduling inputs. Notes, attachment data and URLs stay with the
  // original objects, which are restored by index after projecting the calendar.
  const days = planner<Array<[string, Projection]>>('plan.schedule', {
    plan, first, last, today, catalog: lessons,
    records: records.map(({ date, recordedAt, title, track, outcome, minutes }) =>
      ({ date, recordedAt, title, track, outcome, minutes })),
  })
  const result = new Map<string, PlannedDay>()
  for (const [date, day] of days) {
    const tasks = day.tasks.map(task => {
      const url = byId.get(task.id)?.url
      return url ? { ...task, url } : task
    })
    result.set(date, {
      ...day, tasks, stage: stages[day.stage - 1] ?? null,
      completed: day.completed.map(index => records[index]),
    })
  }
  return result
}
