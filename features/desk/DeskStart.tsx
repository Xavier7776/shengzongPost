'use client'

import { useEffect, useState } from 'react'
import { useSession } from 'next-auth/react'
import StudyLoading from '@/app/study/loading'
import { chinaDate } from '@/lib/learn/document'
import { defaultPlan, isPlanDate } from '../study-plan/model'
import StudyWorkspace from '../study-plan/StudyWorkspace'
import { cached } from './cache'
import type { Home } from './delta'
import { readHome, SessionChanged } from './read'

function login() {
  const from = new URLSearchParams(location.search).get('view') === 'bank' ? 'questions' : 'study'
  location.replace('/admin/login?from=' + from)
}

export default function DeskStart() {
  const { data, status } = useSession()
  const user = data?.user as { id?: string; role?: string } | undefined
  const owner = user?.role === 'admin' ? Number(user.id) : 0
  useEffect(() => {
    if (status !== 'loading' && !owner) login()
  }, [status, owner])
  return owner ? <AccountDesk key={owner} owner={owner} /> : <StudyLoading />
}

function AccountDesk({ owner }: { owner: number }) {
  const [home, show] = useState<Home>()
  const [failed, fail] = useState(false)
  const [view] = useState(() => {
    const query = new URLSearchParams(location.search)
    return query.get('mode') === 'practice' ? 'practice' : query.get('view') ?? undefined
  })

  useEffect(() => {
    const c = new AbortController()
    async function start() {
      const base = await cached<Home>(owner, 'home')
      if (c.signal.aborted) return
      if (base) show(base)
      const next = await readHome(owner, base, c.signal)
      if (c.signal.aborted) return
      show(next)
    }
    void start().catch(error => {
      if (c.signal.aborted) return
      if (error instanceof SessionChanged) { show(undefined); login() }
      else fail(true)
    })
    return () => c.abort()
  }, [owner])

  if (!home) return failed
    ? <main role="alert" className="p-8">工作台暂时无法打开。<button onClick={() => location.reload()}>重试</button></main>
    : <StudyLoading />
  const today = chinaDate()
  const earliest = home.records.findLast(entry => entry.date <= today && isPlanDate(entry.date))
  return <StudyWorkspace owner={owner} start={view} today={today} loadFailed={false}
    initialPlan={home.plan ?? { snapshot: defaultPlan(earliest?.date ?? today), revision: 0 }}
    initialRecords={home.records} stale={failed} />
}
