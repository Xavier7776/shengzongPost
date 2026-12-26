'use client'

import { useEffect, useImperativeHandle, useRef, useState, type Ref } from 'react'
import { ArrowDownRight, Maximize2, Pause, Play, RotateCcw, Timer } from 'lucide-react'
import s from './focusTimer.module.css'

const key = 'mindstack.focus.v1'
const durations = [15, 25, 30, 45, 60]
const fresh = (minutes = 30) => ({ minutes, seconds: minutes * 60, end: 0 })
type Clock = ReturnType<typeof fresh>

function readClock(): Clock {
  try {
    const value = JSON.parse(localStorage.getItem(key) || 'null')
    if (value && durations.includes(value.minutes) && Number.isInteger(value.seconds)
      && value.seconds >= 0 && value.seconds <= value.minutes * 60 && Number.isSafeInteger(value.end)
      && value.end >= 0 && value.end <= Date.now() + value.minutes * 60000) return value
  } catch { /* Storage can be unavailable in a private browser. */ }
  return fresh()
}

function remaining(clock: Clock) {
  return clock.end ? Math.max(0, Math.ceil((clock.end - Date.now()) / 1000)) : clock.seconds
}

export default function FocusTimer({ compact = false, ref }: { compact?: boolean; ref?: Ref<{ show: () => void }> }) {
  const dialog = useRef<HTMLDialogElement>(null)
  const [clock, setClock] = useState(() => fresh())
  const [seconds, setSeconds] = useState(clock.seconds)
  function display(next: Clock) {
    setClock(next)
    setSeconds(remaining(next))
  }
  function update(next: Clock) {
    display(next)
    try {
      localStorage.setItem(key, JSON.stringify(next))
      window.dispatchEvent(new Event(key))
    } catch { /* Keep counting in memory. */ }
  }
  useEffect(() => {
    const restore = () => display(readClock())
    const sync = (event: StorageEvent) => { if (!event.key || event.key === key) restore() }
    restore()
    window.addEventListener('storage', sync)
    window.addEventListener(key, restore)
    window.addEventListener('pageshow', restore)
    return () => {
      window.removeEventListener('storage', sync)
      window.removeEventListener(key, restore)
      window.removeEventListener('pageshow', restore)
    }
  }, [])
  const running = !!clock.end && seconds > 0
  useEffect(() => {
    if (!running) return
    const tick = () => setSeconds(remaining(clock))
    const interval = window.setInterval(tick, 500)
    document.addEventListener('visibilitychange', tick)
    return () => {
      clearInterval(interval)
      document.removeEventListener('visibilitychange', tick)
    }
  }, [running, clock])

  const time = [Math.floor(seconds / 60), seconds % 60].map(n => String(n).padStart(2, '0')).join(':')
  const label = !seconds ? '再来一轮' : seconds < clock.minutes * 60 ? '继续专注' : '开始专注'
  const show = () => dialog.current?.showModal()
  useImperativeHandle(ref, () => ({ show }))
  function toggle() {
    const left = remaining(clock)
    update(running ? { ...clock, end: 0, seconds: left }
      : { ...clock, end: Date.now() + (left || clock.minutes * 60) * 1000 })
  }

  return <>
    {compact ? <button type="button" className={s.compact} onClick={show} title="窗景专注" aria-label={'窗景专注 ' + time}>
      <Timer/>{time}
    </button> : <section className={s.card} aria-label="快捷专注">
      <h2>快捷专注<button type="button" onClick={show} title="打开窗景"><Maximize2/></button></h2>
      <button type="button" onClick={show} className={s.scene} style={{ backgroundImage: "url(/study-window-small.webp)" }} aria-label="进入窗景专注"/>
      <strong role="timer">{time}</strong>
      <button type="button" className={s.start} onClick={() => { if (!running) toggle(); show() }}>
        {running ? <Maximize2/> : <Play/>}{running ? '返回专注' : label}
      </button>
    </section>}
    <dialog ref={dialog} className={s.window} style={{ backgroundImage: "url(/study-window.webp)" }} aria-label="窗景专注">
      <button type="button" className={s.close} onClick={() => dialog.current?.close()}><ArrowDownRight/>收起窗景</button>
      <div className={s.glass}>
        <p role="status">{running ? '专注中' : !seconds ? '专注完成' : seconds === clock.minutes * 60 ? '准备专注' : '已暂停'}</p>
        <div role="timer">{time}</div>
        <div className={s.controls}>
          <select aria-label="专注时长" disabled={running || seconds > 0 && seconds < clock.minutes * 60}
            value={clock.minutes} onChange={e => update(fresh(Number(e.target.value)))}>
            {durations.map(n => <option value={n} key={n}>{n} 分钟</option>)}
          </select>
          <button type="button" onClick={toggle}>{running ? <><Pause/>暂停</> : <><Play/>{label}</>}</button>
          <button type="button" onClick={() => update(fresh(clock.minutes))} title="重置计时"><RotateCcw/></button>
        </div>
      </div>
    </dialog>
  </>
}
