'use client'

import { useRef, useState } from 'react'
import { Check, X } from 'lucide-react'
import examples from './sample.json'

export default function PracticeSample() {
  const [questions, setQuestions] = useState(examples)
  const [index, setIndex] = useState(0)
  const [answers, setAnswers] = useState<string[]>([])
  const region = useRef<HTMLElement>(null)
  const current = questions[index]
  const choice = answers[index]
  const misses = questions.filter((q, i) => answers[i] && answers[i] !== q.answer)
  const done = answers.length === questions.length

  function go(i: number, restart?: typeof examples) {
    if (restart) {
      setQuestions(restart)
      setAnswers([])
    }
    setIndex(i)
    requestAnimationFrame(() => {
      region.current?.focus({ preventScroll: true })
      region.current?.scrollIntoView({ block: 'start' })
    })
  }

  return <section className="ms-result" tabIndex={-1} ref={region} aria-label="书店自提情景练习">
    <div className="ms-preview">
      <h2>{questions === examples ? '到店自提' : '错题重练'}</h2>
      <strong>{index + 1} / {questions.length}</strong>
    </div>
    <progress aria-label="本轮已答" max={questions.length} value={answers.length} />
    <blockquote className="rule"><b>店内规定 · 第 {current.ref} 条</b>{current.quote}</blockquote>
    <h3>{current.stem}</h3>
    {current.options.map((text, i) => {
      const key = 'ABCD'[i]
      const state = choice && (current.answer === key ? 'correct' : choice === key ? 'miss' : undefined)
      return <button key={current.ref + key} type="button" className="ms-choice"
        disabled={!!choice} data-status={state}
        onClick={() => setAnswers([...answers, key])}>
        <b>{key}</b><span>{text}</span>
        {state === 'correct' && <Check size={20} aria-hidden />}
        {state === 'miss' && <X size={20} aria-hidden />}
      </button>
    })}
    <div role="status">
      {choice && <article data-good={choice === current.answer}>
        <strong>{choice === current.answer ? '答对了' : '你选了 ' + choice} · 正确答案 {current.answer}</strong>
        <p>{current.why}</p>
        {done && <p>本轮答对 {questions.length - misses.length} / {questions.length} 题。</p>}
      </article>}
    </div>
    {choice && <div className="ms-row ms-turn">
      {done ? <>
        <button type="button" className="ms-lite" onClick={() => go(0, examples)}>重新做全部</button>
        {misses.length ? <button type="button" className="ms-main" onClick={() => go(0, misses)}>重练 {misses.length} 道错题</button>
          : <a className="ms-main" href="#samples">查看免费模板</a>}
      </> : <button type="button" className="ms-main" onClick={() => go(index + 1)}>下一题</button>}
    </div>}
  </section>
}
