'use client'

import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import LearningDesk from '../desk/LearningDesk'
import type { Question } from '../questions/model'
import RecordEditor, { type TaskRecordDraft } from '@/features/study-records/RecordEditor'
import { readHome, SessionChanged } from '../desk/read'
import { remember } from '../desk/cache'
import { writeStudyRecord } from '@/features/study-records/client'
import { limits, outcomes, type Outcome, type Entry, type SavedEntry } from '@/features/study-records/model'
import { chinaDate } from '@/lib/learn/document'
import { addDays, defaultDay, defaultPlan, type SavedPlan, type StudyPlan } from './model'
import { deferDay, planSchedule, type PlannedTask } from './planner'
import { DayEditor } from './PlanForms'
import { ProjectLibrary } from './ProjectGuide'
import PlanDay from './PlanDay'
import quizzes from '@/native/assets/article-quizzes.json'

const chapters: Record<string, { lesson: string; questions: string[][]; code?: string }> = quizzes
const api = '/api/admin/study-plan'
const noRecords: readonly SavedEntry[] = []
const subtleAction = 'inline-flex min-h-10 items-center gap-1.5 rounded-md px-2 text-sm font-semibold text-slate-700 enabled:hover:bg-slate-100 disabled:opacity-50 focus-visible:outline focus-visible:outline-2 focus-visible:outline-blue-600'
async function apiData(response: Response) {
  const data = await response.json().catch(() => null)
  if (!response.ok) throw new Error(data?.error ?? '服务暂不可用，请重试。')
  return data
}

export default function StudyWorkspace({ owner, bank, start, initialPlan, initialRecords, today: initialToday, loadFailed, stale = false }: {
  owner: number; bank?: Question[] | null; stale?: boolean; start?: string
  initialPlan: SavedPlan; initialRecords: SavedEntry[] | undefined; today: string; loadFailed: boolean
}) {
  const [saved, setSaved] = useState(initialPlan)
  const [recordList, setRecordList] = useState<SavedEntry[] | null | undefined>(initialRecords)
  const [recordsFailed, setRecordsFailed] = useState(stale)
  const [today, setToday] = useState(initialToday)
  const [editDay, setEditDay] = useState(false)
  const taskDrafts = useRef(new Map<string, TaskRecordDraft>())
  const [recordDraft, setRecordDraft] = useState<{
    id: string
    planDate: string
    key: string
    entry: TaskRecordDraft
  } | null>(null)
  const [feedback, setFeedback] = useState<{record: SavedEntry; solution: string}>()
  const [busy, setBusy] = useState(false)
  const [unavailable, setUnavailable] = useState(loadFailed)
  const [notice, setNotice] = useState('')
  const [error, setError] = useState(loadFailed ? '暂时无法读取已保存的计划。' : '')
  const [conflict, setConflict] = useState(loadFailed)
  const requestInFlight = useRef(false)
  const recordsRead = useRef<AbortController | null>(null)
  const recordTrigger = useRef<HTMLElement | null>(null)

  const snapshot = saved.snapshot
  const date = today
  // A single projection prevents tomorrow from reusing today's allocated lessons.
  const schedule = useMemo(() => planSchedule(snapshot, today, addDays(today, 3), today, recordList ?? noRecords), [snapshot, today, recordList])
  const daily = schedule.get(today)!
  const [justSaved, markSaved] = useState<string>()
  useEffect(() => {
    if (!justSaved) return
    const timer = window.setTimeout(() => markSaved(undefined), 3500)
    return () => window.clearTimeout(timer)
  }, [justSaved])
  const selectedDay = snapshot.days[date] ?? defaultDay

  // A late refresh must never reset a draft or replace a newer local write.
  const [source, setSource] = useState({ initialRecords, stale })
  if (source.initialRecords !== initialRecords || source.stale !== stale) {
    setSource({ initialRecords, stale })
    if (!busy && !editDay && !recordDraft && initialPlan.revision >= saved.revision) setSaved(initialPlan)
    if (!busy && initialRecords) setRecordList(initialRecords)
    setRecordsFailed(stale)
  }

  const latest = useRef({ saved, recordList, editDay, recordDraft })
  useEffect(() => {
    latest.current = { saved, recordList, editDay, recordDraft }
  }, [saved, recordList, editDay, recordDraft])
  useEffect(() => {
    if (recordList) void remember(owner, 'home', { plan: saved.revision ? saved : null, records: recordList })
  }, [owner, saved, recordList])

  const refreshRecords = useCallback(async () => {
    recordsRead.current?.abort()
    const request = new AbortController()
    recordsRead.current = request
    try {
      const { saved, recordList } = latest.current
      const next = await readHome(owner, { plan: saved, records: recordList ?? [] }, request.signal)
      if (!request.signal.aborted) {
        setRecordList(next.records)
        if (next.plan && !latest.current.editDay && !latest.current.recordDraft) {
          const plan = next.plan
          setSaved(current => plan.revision > current.revision ? plan : current)
        }
        setRecordsFailed(false)
      }
    } catch (failure) {
      if (request.signal.aborted) return
      if (failure instanceof SessionChanged) { location.reload(); return }
      setRecordList(current => current ?? null)
      setRecordsFailed(true)
      throw failure
    } finally {
      if (recordsRead.current === request) recordsRead.current = null
    }
  }, [owner])

  useEffect(() => {
    function refreshWhenVisible() {
      if (document.visibilityState !== 'visible') return
      setToday(chinaDate())
      if (!recordsRead.current && !requestInFlight.current) void refreshRecords().catch(() => undefined)
    }
    if (initialRecords === undefined) refreshWhenVisible()
    window.addEventListener('online', refreshWhenVisible)
    document.addEventListener('visibilitychange', refreshWhenVisible)
    const interval = window.setInterval(refreshWhenVisible, 60_000)
    return () => {
      window.removeEventListener('online', refreshWhenVisible)
      window.clearInterval(interval)
      document.removeEventListener('visibilitychange', refreshWhenVisible)
      recordsRead.current?.abort()
      recordsRead.current = null
    }
  }, [initialRecords, refreshRecords])

  async function run<T>(request: () => Promise<T>) {
    if (requestInFlight.current) return
    recordsRead.current?.abort()
    requestInFlight.current = true
    setBusy(true)
    setError('')
    setNotice('')
    try {
      return await request()
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : '操作失败，请重试。')
    } finally {
      requestInFlight.current = false
      setBusy(false)
    }
  }

  function commit(next: StudyPlan, message: string) {
    return run(async () => {
      const response = await fetch(api, {
        method: 'PUT', headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ revision: saved.revision, snapshot: next }),
      })
      if (response.status === 409) setConflict(true)
      const data = await apiData(response)
      setSaved(data.plan)
      setConflict(false)
      setNotice(message)
      return true
    })
  }

  function reload() {
    return run(async () => {
      const data = await apiData(await fetch(api, { cache: 'no-store' }))
      setSaved(data.plan ?? { snapshot: defaultPlan(initialPlan.snapshot.startDate), revision: 0 })
      setUnavailable(false)
      setConflict(false)
      setNotice('已读取最新计划。')
    })
  }

  async function toggleTodayPause() {
    const currentDate = chinaDate()
    if (date !== today || today !== currentDate) { setToday(currentDate); return }
    const pauses = { ...snapshot.pauses }
    if (daily.paused) delete pauses[date]
    else pauses[date] = deferDay(daily, selectedDay)

    const message = daily.paused ? '已恢复今日计划，后续安排已更新。' : '今日已暂停，未完成的任务已顺延。'
    if (await commit({ ...snapshot, pauses }, message)) {
      setEditDay(false)
      setRecordDraft(null)
    }
  }

  function openRecord(task: PlannedTask, planDate = date) {
    recordTrigger.current = document.activeElement instanceof HTMLElement ? document.activeElement : null
    setEditDay(false)
    if (recordDraft?.id === task.id && recordDraft.planDate === planDate) {
      setRecordDraft(null)
      return
    }
    const key = planDate + '/' + task.id
    const entry = taskDrafts.current.get(key) ?? {
      recordId: (planDate > today ? 'web:early_' + planDate + '_' : 'web:') + crypto.randomUUID(),
      title: task.title, date: planDate > today ? today : planDate,
      track: task.track === 'balanced' ? 'other' : task.track,
      minutes: String(Math.min(task.minutes, limits.minutes)), review: task.review || Boolean(task.practice),
      outcome: '', note: '',
    }
    taskDrafts.current.set(key, entry)
    setRecordDraft({ id: task.id, planDate, key, entry })
  }

  const chapter = recordDraft && chapters[recordDraft.id.replace(/-read$/, '-recall')]
  const lesson = recordDraft?.id.endsWith('-read') && chapter ? chapter : undefined
  const attempts = recordDraft && chapter && !lesson ? (recordList ?? []).filter(r => r.date < today &&
    (r.title === recordDraft.entry.title || r.title === recordDraft.entry.title.replace(' · 自测', ' · 复述'))).length : 0
  const quiz = chapter && !lesson ? chapter.questions[attempts % chapter.questions.length] : undefined

  async function grade(outcome: Outcome) {
    if (!feedback) return
    const { record } = feedback
    await run(async () => {
      const entry = { ...record, outcome }
      await writeStudyRecord({ type: 'update', id: record.id, revision: record.revision, entry })
      setRecordList(list => list?.map(r => r.id === entry.id ? { ...entry, revision: entry.revision + 1 } : r))
      setFeedback(undefined)
      setNotice('自评已保存，复习计划已更新。')
    })
  }

  async function saveTask(entry: Entry, id?: string) {
    await run(async () => {
      if (!id) return
      const recorded = { ...entry, id, recordedAt: Date.now() }
      await writeStudyRecord({ type: 'create', entry: recorded })
      if (quiz) setFeedback({ record: { ...recorded, revision: 1 }, solution: quiz[1] })
      if (recordDraft) taskDrafts.current.delete(recordDraft.key)
      // Only a confirmed write for the last open task can trigger the animation.
      if (recordDraft?.planDate === today && recorded.date === today && today === chinaDate()
        && daily.tasks.length === 1 && daily.tasks[0].id === recordDraft.id && !recordsFailed) markSaved(id)
      setRecordList(previous => [...(previous ?? noRecords).filter(record => record.id !== id), { ...recorded, revision: 1 }]
        .sort((a, b) => b.date.localeCompare(a.date) || b.recordedAt - a.recordedAt))
      setRecordDraft(null)
      setNotice(recordDraft && recordDraft.planDate > today ? '已计入今天的学习记录，后续计划已更新。' : '学习已记录，后续安排已更新。')
      window.requestAnimationFrame(() => document.getElementById(recorded.date > today ? `forecast-${recorded.date}` : 'day-plan-heading')?.focus())
      await refreshRecords().catch(() => undefined)
    })
  }

  const disabled = busy || unavailable
  const early = recordDraft !== null && recordDraft.planDate > today && schedule.has(recordDraft.planDate)
  const preparing = recordDraft && (recordDraft.planDate === date || early)
  const resource = early ? schedule.get(recordDraft.planDate)?.tasks.find(t => t.id === recordDraft.id)?.url : undefined
  return <LearningDesk records={recordList} owner={owner} bank={bank} start={start} today={today} tasks={practice=><>
    <p role="status" className={notice ? 'mt-3 text-sm font-medium text-blue-800' : 'sr-only'}>{notice}</p>
    {feedback && <details data-feedback open>
      <summary>{feedback.record.title} · 对照解析</summary>
      <pre>{feedback.record.note}</pre>
      <strong>参考解法</strong><pre>{feedback.solution}</pre>
      <p>对照要点自评，未评分按「还需再练」安排。</p>
      <div className="flex flex-wrap gap-3">{Object.entries(outcomes).map(([key, label]) =>
        <button type="button" className={subtleAction} key={key} disabled={busy} onClick={() => grade(key as Outcome)}>{label}</button>)}</div>
    </details>}
    {error && <div className="mt-4 flex flex-wrap items-center gap-2 rounded-lg border border-red-200 bg-red-50 px-4 py-2">
      <p role="alert" className="flex-1 text-sm text-red-800">{error}</p>
      {conflict && <button type="button" className={subtleAction} disabled={busy} onClick={reload}>重新读取计划</button>}
    </div>}
    {recordsFailed && <div className="mt-4 flex items-center gap-2 rounded-lg border border-slate-200 bg-white px-3">
      <p role="status" className="flex-1 text-sm text-slate-700">学习记录暂未更新，计划会在读取成功后重算。</p>
      <button type="button" className={subtleAction} onClick={() => void run(refreshRecords)} disabled={busy}>重试</button>
    </div>}

        <PlanDay schedule={schedule} justSaved={justSaved} practice={practice} date={date} today={today} day={daily} options={selectedDay} busy={disabled} canRecord={Boolean(recordList)}
          editing={editDay && (date < today || (!daily.sundayRest && !daily.paused))} activeTaskId={preparing && !early ? recordDraft.id : undefined}
          earlyTask={early ? recordDraft : undefined}
          onTogglePause={toggleTodayPause}
          onEdit={() => { setRecordDraft(null); setEditDay(!editDay) }} onRecord={openRecord}
          editor={editDay ? <DayEditor key={date + saved.revision} value={selectedDay} disabled={disabled} onCancel={() => setEditDay(false)}
            onReset={async () => {
              const days = { ...snapshot.days }
              delete days[date]
              if (await commit({ ...snapshot, days }, '已恢复当天的日常安排。')) setEditDay(false)
            }}
            onSave={async day => {
              if (!day) { setError('请检查当天的计划设置。'); return }
              if (await commit({ ...snapshot, days: { ...snapshot.days, [date]: day } }, '已保存当天的安排，后续计划已更新。')) setEditDay(false)
            }} /> : preparing ? <RecordEditor key={recordDraft.key} entry={null} draft={recordDraft.entry} today={today} early={early}
              resource={resource} quiz={quiz} lesson={lesson} project={recordDraft.id.startsWith('project-') ? recordDraft.id : undefined}
              onDraftChange={entry => taskDrafts.current.set(recordDraft.key, entry)} busy={disabled} onSave={saveTask}
              onCancel={() => {
                taskDrafts.current.delete(recordDraft.key)
                setRecordDraft(null)
                recordTrigger.current?.focus()
              }} /> : undefined} />
    <ProjectLibrary />
  </>} />
}
