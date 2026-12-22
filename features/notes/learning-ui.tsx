import { useEffect, useRef, useState } from 'react'
import { message, request, type useNotebook } from './client'
import s from './notes.module.css'

export type Props = {
  owner: number; book: ReturnType<typeof useNotebook>; available: boolean; busy: boolean
  onActivity:()=>void
  jump: (id: string, quote?: string) => void
}

export function useRead<T>(url: string, refresh: string): {data?: T; error?: string} {
  const [result,set] = useState<{ key:string; data?:T; error?:string }>()
  const key = url + refresh
  useEffect(() => {
    if (!url) return
    const controller = new AbortController()
    request<T>(url,undefined,controller.signal).then(data => {
      if (!controller.signal.aborted) set({ key,data })
    }).catch(err => { if (!controller.signal.aborted) set({key,error:message(err)}) })
    return () => controller.abort()
  },[url,key])
  return result?.key === key ? result : {}
}

export function useTask() {
  const [working,work] = useState(false)
  const [error,warn] = useState('')
  const active = useRef<AbortController | null>(null)
  useEffect(() => () => active.current?.abort(),[])
  async function run(fn: (signal:AbortSignal) => Promise<void>) {
    if (active.current) return
    const controller = new AbortController()
    active.current = controller
    work(true)
    warn('')
    try { await fn(controller.signal) }
    catch (err) { if (!controller.signal.aborted) warn(message(err)) }
    finally { active.current = null; work(false) }
  }
  return { working, error, run }
}

export function Feedback({error,loading}:{error?:string; loading?:string}) {
  if (error) return <p role="alert" className={s.error}>{error}</p>
  return loading ? <p className={s.progress} role="status">{loading}</p> : null
}
