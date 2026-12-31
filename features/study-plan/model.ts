import { planner } from '@/shared/rust/planner'
import { isObject, isStudyDate } from '@/features/study-records/model'

export const focusLabels = {
  balanced: '按原计划',
  algorithm: '算法题',
  backend: 'Java 后端',
  ai: 'AI 系统工程',
  project: '项目实践',
  hardware: '嵌入式与硬件',
} as const
export const modeLabels = { normal: '标准', busy: '忙碌（30 分钟，复习不限）', rest: '休息' } as const
export type Focus = keyof typeof focusLabels
export type Mode = keyof typeof modeLabels
export type ExtraTask = { title: string; minutes: number }
export type DayOverride = { minutes: number | null; mode: Mode; focus: Focus; extra: ExtraTask | null }
export type DeferredTask = { id: string; minutes: number; practice?: true; title?: string }
export type StudyPlan = {
  startDate: string
  weekdayMinutes: number
  weekendMinutes: number
  sundayRest: boolean
  days: Record<string, DayOverride>
  pauses?: Record<string, DeferredTask[]>
}
export type Adjustment = { date: string; day: DayOverride }
export type Proposal = { explanation: string; changes: Adjustment[] }
export type SavedPlan = { snapshot: StudyPlan; revision: number }

export const defaultDay: DayOverride = { minutes: null, mode: 'normal', focus: 'balanced', extra: null }

export const defaultPlan = (startDate: string): StudyPlan => ({
  startDate, weekdayMinutes: 90, weekendMinutes: 150, sundayRest: false, days: {},
})

export function isPlanDate(value: unknown): value is string {
  return isStudyDate(value) && value >= '1900-01-01' && value <= '2100-12-31'
}

function textValue(value: unknown, max: number) {
  return typeof value === 'string' && value.trim().length > 0 && value.length <= max && !value.includes('\0')
    ? value.trim() : null
}

export function parseDay(value: unknown): DayOverride | null {
  return planner<DayOverride | null>('study.day', value)
}

export function parseStudyPlan(value: unknown): StudyPlan | null {
  return planner<StudyPlan | null>('study.plan', value)
}

export function addDays(value: string, days: number) {
  const date = new Date(value + 'T00:00:00Z')
  date.setUTCDate(date.getUTCDate() + days)
  return date.toISOString().slice(0, 10)
}

export function startOfWeek(value: string) {
  const weekday = new Date(value + 'T00:00:00Z').getUTCDay()
  return addDays(value, -((weekday + 6) % 7))
}

export function addMonths(value: string, months: number) {
  const date = new Date(value + 'T00:00:00Z')
  const day = date.getUTCDate()
  date.setUTCDate(1)
  date.setUTCMonth(date.getUTCMonth() + months)
  const last = new Date(Date.UTC(date.getUTCFullYear(), date.getUTCMonth() + 1, 0)).getUTCDate()
  date.setUTCDate(Math.min(day, last))
  return date.toISOString().slice(0, 10)
}

export function parseProposal(value: unknown, date: string): Proposal | null {
  if (!isObject(value) || !Array.isArray(value.changes) || value.changes.length > 7) return null
  const explanation = textValue(value.explanation, value.changes.length ? 400 : 1200)
  if (!explanation) return null
  const latest = addDays(date, 7)
  const seen = new Set<string>()
  const changes: Adjustment[] = []
  for (const change of value.changes) {
    if (!isObject(change) || !isPlanDate(change.date) || change.date < date || change.date > latest || seen.has(change.date)) return null
    const day = parseDay(change.day)
    if (!day) return null
    seen.add(change.date)
    changes.push({ date: change.date, day })
  }
  return { explanation, changes: changes.sort((a, b) => a.date.localeCompare(b.date)) }
}

export function importMobilePlan(input: string, current: StudyPlan): StudyPlan | null {
  let data: unknown
  try { data = JSON.parse(input) } catch { return null }
  if (!isObject(data) || data.format !== 'studypilot-backup' || data.version !== 1
    || !isObject(data.settings) || !Array.isArray(data.dayModes)) return null
  const days = { ...current.days }
  for (const row of data.dayModes) {
    if (!isObject(row) || !isPlanDate(row.date) || !['NORMAL', 'BUSY', 'REST'].includes(row.mode as string)) return null
    if (!days[row.date]) days[row.date] = { ...defaultDay, mode: (row.mode as string).toLowerCase() as Mode }
  }
  return parseStudyPlan({ ...data.settings, sundayRest: current.sundayRest, days, pauses: current.pauses })
}
