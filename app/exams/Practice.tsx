'use client'

import { useEffect, useRef, useState } from 'react'
import { ArrowRight, Check, RotateCcw, X } from 'lucide-react'
import type { Subject } from './subjects'
import s from './room.module.css'

type Round = { ids: number[]; pos: number; answers: Record<number, string> }

function restore(key: string, item: Subject): Round | null {
  try {
    const r: Round = JSON.parse(sessionStorage.getItem(key) || 'null')
    if (!r || !Array.isArray(r.ids) || !r.ids.length || !Number.isInteger(r.pos) ||
      r.ids[r.pos] === undefined || !r.ids.every(i => Number.isInteger(i) && !!item.q[i]) ||
      new Set(r.ids).size !== r.ids.length || !r.answers || typeof r.answers !== 'object' ||
      !Object.entries(r.answers).every(([i, a]) => r.ids.includes(+i) && /^[A-D]$/.test(a))) return null
    return r
  } catch { return null }
}

export default function Practice({ item }: { item: Subject }) {
  const key = 'exam:v1:' + item.id
  const all = item.q.map((_, i) => i)
  const [round, setRound] = useState<Round>({ ids: all, pos: 0, answers: {} })
  const title = useRef<HTMLHeadingElement>(null)
  const feedback = useRef<HTMLDivElement>(null)
  const changed = useRef(false)
  useEffect(() => {
    const frame = requestAnimationFrame(() => {
      const saved = restore(key, item)
      if (saved && !changed.current) setRound(saved)
    })
    return () => cancelAnimationFrame(frame)
  }, [key, item])

  const { ids, pos, answers } = round
  const id = ids[pos]
  const q = item.q[id]
  const choice = answers[id]
  const done = ids.filter(i => answers[i])
  const wrong = done.filter(i => answers[i] !== item.q[i].answer)
  const complete = ids.length === done.length
  const next = ids.findIndex((i, n) => n > pos && !answers[i])
  function update(value: Round, answering = false) {
    changed.current = true
    setRound(value)
    try { sessionStorage.setItem(key, JSON.stringify(value)) } catch { /* Private browsing */ }
    requestAnimationFrame(() => {
      const target = answering ? feedback.current : title.current
      target?.focus({ preventScroll: true })
      target?.scrollIntoView({ block: answering ? 'nearest' : 'start', behavior: 'instant' })
    })
  }
  return <>
    <section className={s.quiz} aria-label="答题区">
      <div className={s.topic}><b>单选　{pos + 1} / {ids.length}</b>{q.domain}</div>
      <h2 ref={title} tabIndex={-1}>{q.stem}</h2>
      <div role="group" aria-label="选择答案，选中后立即判题" className={s.answers}>
        {Object.entries(q.options).map(([letter, text]) => {
          const correct = choice && letter === q.answer
          const picked = choice === letter
          return <button type="button" key={letter} aria-disabled={!!choice}
            className={correct ? s.right : picked ? s.wrong : undefined}
            onClick={() => !choice && update({ ...round, answers: { ...answers, [id]: letter } }, true)}>
            <b>{letter}</b><span>{text}</span>
            {correct ? <Check aria-label="正确答案" /> : picked ? <X aria-label="选错了" /> : null}
          </button>
        })}
      </div>
      {choice ? <>
        <div className={s.feedback} ref={feedback} tabIndex={-1} role="group"
          aria-label={choice === q.answer ? '答对了，答案是 ' + choice : '你选了 ' + choice + '，正确答案是 ' + q.answer}>
          <strong>{choice === q.answer ? '答对了！' : '你选了 ' + choice + '，正确答案是 ' + q.answer}</strong>
          <p>{q.why}</p>
        </div>
        <div className={s.actions}>
          {complete ? <>
            <strong>本轮答对 {done.length - wrong.length} / {ids.length} 题</strong>
            {wrong.length > 0 && <button className={s.primary} onClick={() => update({ ids: wrong, pos: 0, answers: {} })}>
              重练 {wrong.length} 道错题 <ArrowRight size={17} aria-hidden /></button>}
            <button className={s.back} onClick={() => update({ ids: all, pos: 0, answers: {} })}>
              <RotateCcw size={16} aria-hidden />重做整组</button>
          </> : <button className={s.primary} onClick={() => update({ ...round, pos: next >= 0 ? next : ids.findIndex(i => !answers[i]) })}>
            下一道未答题 <ArrowRight size={18} aria-hidden /></button>}
        </div>
      </> : <p className={s.hint}>选择一项，立即查看答案和解析。</p>}
    </section>
    <section className={s.map} aria-label="答题卡">
      <div className={s.line}><h2>答题卡</h2><span>已答 {done.length} / {ids.length}</span></div>
      <progress aria-label="本轮进度" value={done.length} max={ids.length} />
      <div className={s.numbers}>
        {ids.map((i, n) => {
          const good = answers[i] === item.q[i].answer
          const state = !answers[i] ? '未答' : good ? '答对' : '答错'
          return <button key={i} aria-current={n === pos ? 'step' : undefined} aria-label={'第' + (n + 1) + '题，' + state}
            className={!answers[i] ? undefined : good ? s.right : s.wrong}
            onClick={() => update({ ...round, pos: n })}>
            {n + 1}{answers[i] && (good ? <Check size={12} aria-hidden /> : <X size={12} aria-hidden />)}
          </button>
        })}
      </div>
    </section>
  </>
}
