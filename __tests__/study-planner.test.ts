import { describe, expect, it } from 'vitest'
import { addMonths, defaultDay, defaultPlan, importMobilePlan, parseProposal, parseStudyPlan } from '@/features/study-plan/model'
import { deferDay, getPlanStage, planDay, planSchedule } from '@/features/study-plan/planner'
import type { SavedEntry } from '@/features/study-records/model'

describe('StudyPilot web plan', () => {
  const day = '2026-11-20'
  const prior: SavedEntry = {
    id: 'android:fixture', title: '1. 两数之和', track: 'algorithm', date: '2026-11-19', minutes: 30,
    outcome: 'independent', recordedAt: 1795080000000, revision: 1, note: '不发送给 AI 的私人笔记', review: false,
  }
  it('includes a Java block on weekdays and standard weekends', () => {
    const plan = defaultPlan(day)
    expect(planDay(plan, day, []).tasks.map(x => x.id)).toEqual(['lc-1', 'java-1-read', 'lc-206'])
    expect(planDay(plan, '2026-11-21', []).tasks.map(x => [x.id, x.minutes]))
      .toEqual([['java-1-read', 30], ['hw-1', 60], ['lc-1', 30], ['project-1', 30]])
  })
  it('reserves Java when 80 of 150 weekend minutes have already been recorded', () => {
    const saturday = '2026-11-21'
    const plan = defaultPlan(day)
    const records: SavedEntry[] = [
      { ...prior, id: 'web:pair', date: saturday, minutes: 20 },
      { ...prior, id: 'web:list', title: '206. 反转链表', date: saturday, minutes: 20, outcome: 'hinted' },
      { ...prior, id: 'web:window', title: '3. 无重复字符的最长子串', date: saturday, minutes: 20 },
      { ...prior, id: 'web:project', title: '请求入口与依赖', track: 'project', date: saturday, minutes: 20 },
    ]
    const remaining = planDay(plan, saturday, [prior, ...records])
    expect(remaining.spent).toBe(80)
    expect(remaining.tasks.map(task => [task.id, task.minutes])).toEqual([['java-1-read', 30], ['hw-1', 40]])
    const afterJava = planDay(plan, saturday, [...records, {
      ...prior, id: 'web:java', date: saturday, minutes: 30, track: 'backend', title: remaining.tasks[0].title,
    }])
    expect(afterJava.tasks.every(task => task.track !== 'backend')).toBe(true)
  })
  it('protects due reviews and explicit weekend priorities within a tight budget', () => {
    const saturday = '2026-11-21'
    const plan = defaultPlan(day)
    plan.days[saturday] = { ...defaultDay, minutes: 25 }
    const tasks = planDay(plan, saturday, [prior]).tasks
    expect(tasks.map(task => [task.id, task.minutes])).toEqual([['lc-1', 15], ['java-1-read', 10]])
    plan.days[saturday] = { ...defaultDay, minutes: 70, focus: 'hardware' }
    expect(planDay(plan, saturday, []).tasks.map(task => [task.id, task.minutes]))
      .toEqual([['hw-1', 60], ['java-1-read', 10]])
    plan.days[saturday] = { ...defaultDay, mode: 'rest' }
    expect(planDay(plan, saturday, [prior]).tasks).toEqual([])
  })
  it('allocates time to overdue reviews first and subtracts completed minutes', () => {
    const plan = defaultPlan('2026-11-19')
    plan.days[day] = { ...defaultDay, minutes: 45, focus: 'backend' }
    const tracked = { ...prior, id: 'web:session', title: '自定义摸底', date: day, minutes: 10 }
    const result = planDay(plan, day, [prior, tracked])
    expect(result.tasks[0]).toMatchObject({ id: 'lc-1', minutes: 15, review: true })
    expect(result.tasks[1]).toMatchObject({ id: 'java-1-read', minutes: 20 })
    expect(result.spent).toBe(10)
    expect(result.tasks.reduce((n, row) => n + row.minutes, 0)).toBeLessThanOrEqual(35)
    plan.days[day] = { ...defaultDay, minutes: 45, mode: 'rest' }
    expect(planDay(plan, day, [prior]).tasks).toEqual([])
  })
  it('projects consecutive tasks and keeps later weeks consistent when opened directly', () => {
    const plan = defaultPlan(day)
    const schedule = planSchedule(plan, day, '2026-11-29', day, [])
    const todayIds = schedule.get(day)!.tasks.map(task => task.id)
    const tomorrowIds = schedule.get('2026-11-21')!.tasks.map(task => task.id)
    expect(tomorrowIds).toEqual(['java-2-read', 'hw-1', 'lc-3', 'project-1'])
    expect(tomorrowIds.some(id => todayIds.includes(id))).toBe(false)
    const nextWeek = planSchedule(plan, '2026-11-23', '2026-11-29', day, [])
    expect(nextWeek.get('2026-11-23')!.tasks).toEqual(schedule.get('2026-11-23')!.tasks)
    expect(schedule.get('2026-11-22')!.tasks.map(task => task.id)).not.toEqual(tomorrowIds)
  })
  it('offers every due review even after spending the budget and only requeues genuine retries', () => {
    const plan = defaultPlan('2026-11-19')
    plan.days[day] = { ...defaultDay, minutes: 15 }
    plan.days['2026-11-21'] = { ...defaultDay, mode: 'rest' }
    const other = { ...prior, id: 'android:other', title: '206. 反转链表' }
    const records = [prior, other]
    const estimate = planSchedule(plan, day, '2026-11-22', day, records)
    expect(estimate.get(day)!.tasks.map(task => task.id)).toEqual(['lc-1', 'lc-206'])
    expect(estimate.get(day)!.dueCount).toBe(2)
    expect(estimate.get('2026-11-21')!.tasks).toEqual([])
    expect(estimate.get('2026-11-22')!.tasks.some(task => task.review)).toBe(false)
    const recorded = { ...prior, id: 'web:later', date: day, minutes: 20, outcome: 'again' as const, review: true }
    const adjusted = planSchedule(plan, day, '2026-11-22', day, [...records, recorded])
    expect(adjusted.get(day)!.completed).toEqual([recorded])
    expect(adjusted.get(day)!.tasks.map(t => t.id)).toEqual(['lc-206'])
    expect(adjusted.get('2026-11-22')!.tasks.filter(t => t.review).map(t => t.id)).toEqual(['lc-1'])
    const done = planDay(plan, day, [...records, recorded, { ...other, id: 'web:other', date: day, review: true }])
    expect(done).toMatchObject({ spent: 50, dueCount: 0, tasks: [] })
  })
  it('lists overdue algorithms and first Java and Agent exams together on a busy day', () => {
    const plan = defaultPlan('2026-11-17')
    plan.days[day] = { ...defaultDay, mode: 'busy' }
    const records: SavedEntry[] = [
      { ...prior, date: '2026-11-17' },
      { ...prior, id: 'web:java', track: 'backend', title: '线程安全与竞态条件 · 理解' },
      { ...prior, id: 'web:agent', track: 'ai', title: '手写 Agent Loop：模型与工具调用 · 理解' },
      { ...prior, id: 'web:extra', date: day, minutes: 30, title: '已做的任务' },
    ]
    const today = planDay(plan, day, records)
    expect(today).toMatchObject({ budget: 30, spent: 30, dueCount: 3 })
    expect(today.tasks.map(t => t.id)).toEqual(['lc-1', 'java-7-recall', 'java-28-recall'])
    expect(today.tasks.every(t => t.review && t.minutes === 15)).toBe(true)
    const next = planSchedule(plan, '2026-11-19', day, '2026-11-19', records.slice(1, 3))
    expect(next.get(day)!.tasks.filter(t => t.review)).toHaveLength(2)
  })
  it('keeps explicitly chosen work available after meeting the daily goal', () => {
    const plan = defaultPlan(day)
    plan.days[day] = { ...defaultDay, minutes: 15, extra: { title: '加练', minutes: 60 } }
    const finished = { ...prior, date: day, minutes: 90 }
    const extra = { ...prior, id: 'web:chosen', date: day, title: '加练', minutes: 60 }
    expect(planDay(plan, day, [finished]).tasks).toMatchObject([{ id: 'custom', minutes: 60 }])
    expect(planDay(plan, day, [finished, extra])).toMatchObject({ spent: 150, tasks: [] })
  })
  it('leaves every fixed Sunday free, even with a day override, and carries due reviews to Monday', () => {
    const saturday = '2026-11-21'
    const sunday = '2026-11-22'
    const monday = '2026-11-23'
    const plan = { ...defaultPlan(day), sundayRest: true }
    plan.days[sunday] = { ...defaultDay, minutes: 120, extra: { title: '自定义任务', minutes: 45 } }
    const record = { ...prior, date: saturday }
    const schedule = planSchedule(plan, saturday, '2026-11-29', saturday, [record])
    expect(schedule.get(saturday)).toMatchObject({ budget: 150, sundayRest: false })
    expect(schedule.get(sunday)).toMatchObject({ budget: 0, sundayRest: true, dueCount: 1, tasks: [] })
    expect(schedule.get(monday)!.tasks[0]).toMatchObject({ id: 'lc-1', review: true })
    expect(schedule.get('2026-11-29')).toMatchObject({ budget: 0, sundayRest: true, tasks: [] })
    expect(planDay(plan, sunday, [{ ...record, date: sunday }]).spent).toBe(30)
  })
  it('carries paused tasks over a rest day and retains them until a real record or a projected slot', () => {
    const saturday = '2026-11-21'
    const sunday = '2026-11-22'
    const monday = '2026-11-23'
    const tuesday = '2026-11-24'
    const options = { ...defaultDay, extra: { title: '读论文方法部分', minutes: 30 } }
    const base = { ...defaultPlan(day), sundayRest: true, days: { [saturday]: options, [monday]: { ...defaultDay, minutes: 60 } } }
    const review = { ...prior, date: day }
    const finished: SavedEntry = { ...prior, id: 'web:finished', date: saturday, track: 'project', title: '请求入口与依赖', minutes: 15 }
    const records = [review, finished]
    const original = planDay(base, saturday, records)
    const pause = deferDay(original, options)
    expect(pause).not.toContainEqual(expect.objectContaining({ id: 'lc-1' }))
    expect(pause).toContainEqual({ id: 'hw-1', minutes: 60 })
    const plan = parseStudyPlan({ ...base, pauses: { [saturday]: pause } })!
    const schedule = planSchedule(plan, saturday, tuesday, saturday, records)
    expect(schedule.get(saturday)).toMatchObject({ budget: 0, paused: true, tasks: [], completed: [finished] })
    expect(schedule.get(sunday)).toMatchObject({ sundayRest: true, tasks: [] })
    expect(schedule.get(monday)!.tasks.slice(0, 2)).toMatchObject([
      { id: 'lc-1', review: true, minutes: 15 },
      { title: '读论文方法部分', deferred: true, minutes: 30 },
    ])
    expect(schedule.get(tuesday)!.tasks).toContainEqual(expect.objectContaining({ id: 'hw-1', deferred: true, minutes: 60 }))
    expect(schedule.get(tuesday)!.tasks.some(task => task.title === '读论文方法部分')).toBe(false)
    const completed: SavedEntry = { ...prior, id: 'web:paper', date: monday, title: '读论文方法部分', track: 'other' }
    expect(planDay(plan, tuesday, [...records, completed]).tasks.some(task => task.title === completed.title)).toBe(false)
    expect(planDay(plan, tuesday, records).tasks.some(task => task.title === completed.title)).toBe(true)
    expect(planDay({ ...plan, pauses: {} }, saturday, records)).toEqual(original)
  })
  it('retains a deferred task when a second day is paused', () => {
    const saturday = '2026-11-21'
    const sunday = '2026-11-22'
    const monday = '2026-11-23'
    const plan = { ...defaultPlan(day), pauses: { [saturday]: [{ id: 'hw-1', minutes: 60 }] } }
    const after = planDay(plan, sunday, [])
    const pause = deferDay(after, defaultDay)
    expect(after.tasks).toContainEqual(expect.objectContaining({ id: 'hw-1', deferred: true }))
    expect(pause.some(task => task.id === 'hw-1')).toBe(false)
    const resumed = planDay({ ...plan, pauses: { ...plan.pauses, [sunday]: pause } }, monday, [])
    expect(resumed.tasks.filter(task => task.id === 'hw-1')).toHaveLength(1)
  })
  it('keeps a usable schedule after the first set of topics has been allocated', () => {
    const schedule = planSchedule(defaultPlan(day), '2026-12-16', '2026-12-18', day, [])
    expect([...schedule.values()].every(date => date.tasks.length > 0)).toBe(true)
    expect([...schedule.values()].some(date => date.tasks.some(task => task.practice))).toBe(true)
  })
  it('anchors all stage boundaries to the original start day', () => {
    expect(addMonths('2026-01-31', 2)).toBe('2026-03-31')
    expect(getPlanStage('2026-01-31', '2026-03-30')?.month).toBe(2)
    expect(getPlanStage('2026-01-31', '2026-03-31')?.month).toBe(3)
  })
  it('bounds AI changes to the selected week and accepts portable plan settings', () => {
    const result = { explanation: '调整时长', changes: [{ date: day, day: { ...defaultDay, minutes: 45 } }] }
    expect(parseProposal(result, day)).toEqual(result)
    const explanation = { explanation: '周末还有 70 分钟，可先学 Java。'.repeat(25), changes: [] }
    expect(parseProposal(explanation, day)).toEqual(explanation)
    expect(parseProposal({ ...result, explanation: explanation.explanation }, day)).toBeNull()
    expect(parseProposal({ ...result, changes: [{ date: '2026-11-28', day: defaultDay }] }, day)).toBeNull()
    expect(parseProposal({ ...result, changes: [{ date: day, day: { ...defaultDay, minutes: -1 } }] }, day)).toBeNull()
    expect(importMobilePlan(JSON.stringify({
      format: 'studypilot-backup', version: 1, settings: { startDate: day, weekdayMinutes: 60, weekendMinutes: 120 },
      dayModes: [{ date: day, mode: 'BUSY' }],
    }), { ...defaultPlan(day), sundayRest: true })).toEqual({ startDate: day, weekdayMinutes: 60, weekendMinutes: 120,
      sundayRest: true, days: { [day]: { ...defaultDay, mode: 'busy' } } })
  })
})
