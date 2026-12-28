import { useEffect, useState } from 'react'
import { canPrefetch } from '@/shared/prefetch'
import { message, request } from '../notes/client'
import type { Session } from '../notes/NotesWorkspace'
import type { Entry } from '../notes/model'
import { experimentProject, type Question } from '../questions/model'
import { cached, remember } from './cache'
import { mergeRows, revisions } from './delta'
import { readBank, SessionChanged } from './read'

export function usePrepare(enabled: boolean) {
  const [ready, prepare] = useState(false)
  useEffect(() => {
    if (!enabled || !canPrefetch()) return
    const warm = () => {
      if (canPrefetch() && document.visibilityState !== 'hidden') prepare(true)
    }
    if (window.requestIdleCallback) {
      const id = window.requestIdleCallback(warm, { timeout: 1000 })
      return () => window.cancelIdleCallback(id)
    }
    const id = window.setTimeout(warm, 150)
    return () => window.clearTimeout(id)
  }, [enabled])
  return ready
}

type Directory = Session & { order: string[] }

export function useNotes(owner: number, enabled: boolean) {
  const [session, open] = useState<Session>()
  const [entries, setEntries] = useState<Entry[]>()
  const [error, warn] = useState('')
  const [attempt, retry] = useState(0)
  useEffect(() => {
    if (!enabled) return
    const c = new AbortController()
    async function load() {
      const base = await cached<Session>(owner, 'notes')
      if (c.signal.aborted) return
      if (base?.owner === owner) { open(base); setEntries(base.entries) }
      const data = await request<Directory>('/session?desk=1', {
        owner, known: revisions(base?.entries ?? []), initial: base?.initial?.id,
      }, c.signal)
      if (c.signal.aborted) return
      if (data.owner !== owner) throw Error('登录账号已变化，请刷新工作台。')
      const next = { ...data, initial: data.initial === undefined ? base?.initial ?? null : data.initial,
        entries: mergeRows(base?.entries ?? [], { order: data.order, changes: data.entries }) }
      open(next)
      setEntries(next.entries)
      void remember(owner, 'notes', next)
      if (next.initial) void remember(owner, 'note:' + next.initial.id, next.initial)
    }
    void load().catch(e => { if (!c.signal.aborted) warn(message(e)) })
    const online = () => { warn(''); retry(n => n + 1) }
    window.addEventListener('online', online)
    return () => { c.abort(); window.removeEventListener('online', online) }
  }, [owner, attempt, enabled])
  return { session, entries, setEntries, error, retry: () => { warn(''); retry(n => n + 1) } }
}

const visible = (rows: Question[]) => rows.filter(q => q.project !== experimentProject)

export function useBank(owner: number, initial: Question[] | null | undefined, enabled: boolean) {
  const [questions, update] = useState(() => visible(initial ?? []))
  const [ready, setReady] = useState(initial === undefined ? undefined : initial !== null)
  const [stale, setStale] = useState(false)
  const [attempt, retry] = useState(0)
  useEffect(() => {
    if (initial !== undefined || !enabled) return
    const c = new AbortController()
    async function load() {
      const base = await cached<Question[]>(owner, 'bank')
      if (c.signal.aborted) return
      if (base) { update(base); setReady(true) }
      const next = visible(await readBank(owner, base ?? [], c.signal))
      if (c.signal.aborted) return
      // Do not replace a bank modified by the user during revalidation.
      update(current => !base || current === base ? next : current)
      setReady(true)
      setStale(false)
    }
    void load().catch(e => {
      if (c.signal.aborted) return
      if (e instanceof SessionChanged) { location.reload(); return }
      setReady(value => value ?? false)
      setStale(true)
    })
    const online = () => retry(n => n + 1)
    window.addEventListener('online', online)
    return () => { c.abort(); window.removeEventListener('online', online) }
  }, [owner, initial, enabled, attempt])
  useEffect(() => {
    if (ready && initial === undefined) void remember(owner, 'bank', questions)
  }, [questions, ready, initial, owner])
  return { questions, update, ready, stale }
}
