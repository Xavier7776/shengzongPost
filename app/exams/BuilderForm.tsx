'use client'

import { useRef, useState, type ReactNode } from 'react'
import { example, parseTable, saveFile, type Question } from './table'

export default function BuilderForm({ extras }: { extras?: (rows: Question[], title: string) => ReactNode }) {
  const [raw, setRaw] = useState('')
  const [title, setTitle] = useState('我的专项练习')
  const [error, setError] = useState('')
  const [rows, setRows] = useState<Question[]>([])
  const [pos, setPos] = useState(0)
  const [answers, setAnswers] = useState<Record<number, string>>({})
  const result = useRef<HTMLElement>(null)
  const input = useRef<HTMLTextAreaElement>(null)
  const seq = useRef(0)
  const limit = extras ? 500 : 5
  const q = rows[pos]
  const answer = answers[pos]
  const count = Object.keys(answers).length
  function change(text: string) {
    seq.current++
    setRaw(text)
    setError('')
    setRows([])
    setPos(0)
    setAnswers({})
  }
  const focus = () => requestAnimationFrame(() => result.current?.focus())
  return <>
    <form className="ms-editor" aria-label="制作单选练习" autoComplete="off" onSubmit={e => {
      e.preventDefault()
      try {
        setRows(parseTable(raw, limit))
        setAnswers({})
        setPos(0)
        setError('')
        focus()
      } catch (err) {
        setError((err as Error).message)
        input.current?.focus()
      }
    }}>
      <div className="ms-row"><h2>导入你的题目</h2>
        <button className="ms-lite" type="button" onClick={() => saveFile('单选题模板.csv', '\uFEFF' + example.map(r => r.join(',')).join('\r\n'), 'text/csv;charset=utf-8')}>下载模板 ↓</button>
      </div>
      <label htmlFor="bank-name">练习名称（必填）</label>
      <input id="bank-name" name="title" required pattern=".*\S.*" maxLength={50} value={title} onChange={e => setTitle(e.target.value)} />
      <label htmlFor="csv">题目表格（必填）</label>
      <p id="csv-help">从 Excel 连表头复制七列，或导入 UTF-8 编码的 CSV。每题一行，最多 {limit} 题，四选一。</p>
      <div className="ms-row ms-tools">
        <label className="ms-file">导入 CSV
          <input type="file" name="file" accept=".csv,.tsv,.txt" aria-label="导入 CSV" onChange={async e => {
            const file = e.target.files?.[0]
            e.target.value = ''
            if (!file) return
            change('')
            const token = seq.current
            try {
              if (file.size > 1500000 || !/\.(csv|tsv|txt)$/i.test(file.name)) throw Error()
              const data = new TextDecoder('utf-8', { fatal: true }).decode(await file.arrayBuffer())
              if (token === seq.current) change(data)
            } catch {
              if (token === seq.current) setError('请用 Excel 另存为 CSV UTF-8，大小不超过 1.5 MB。')
            }
          }} />
        </label>
        <button type="button" className="ms-lite" onClick={() => change(example.map(r => r.join('\t')).join('\n'))}>填入示例</button>
        <button type="button" className="ms-lite" onClick={() => change('')}>清空</button>
      </div>
      <textarea id="csv" name="table" required ref={input} spellCheck={false} rows={6} value={raw} onChange={e => change(e.target.value)}
        placeholder="题目　A　B　C　D　答案　解析" aria-invalid={!!error} aria-describedby="csv-help table-error" />
      <div role="alert" id="table-error">{error}</div>
      <button type="submit" className="ms-main">校验并生成练习　→</button>
    </form>
    {q && <section ref={result} tabIndex={-1} className="ms-result" aria-label="试做练习">
      <div className="ms-preview">
        <div><h2>{title}</h2><p>已生成 {rows.length} 题 · 答对 {rows.filter((t, i) => answers[i] === t.answer).length} 题</p></div>
        <strong>{pos + 1} / {rows.length}</strong>
      </div>
      <progress aria-label="已答题数" max={rows.length} value={count} />
      {extras?.(rows, title)}
      <h3>{q.stem}</h3>
      {q.options.map((o, i) => {
        const k = 'ABCD'[i]
        return <button key={k} className="ms-choice" disabled={!!answer}
          data-status={answer && (k === q.answer ? 'correct' : k === answer ? 'miss' : undefined)}
          onClick={() => setAnswers({ ...answers, [pos]: k })}><b>{k}</b><span>{o}</span>{answer && (k === q.answer || k === answer) && <i aria-hidden>{k === q.answer ? '✓' : '×'}</i>}</button>
      })}
      <div role="status">{answer && <article data-good={answer === q.answer}><strong>{answer === q.answer ? '答对了' : '你选了 ' + answer} · 正确答案 {q.answer}</strong><p>{q.why}</p></article>}</div>
      <div className="ms-row ms-turn">
        <button className="ms-lite" disabled={!pos} onClick={() => { setPos(pos - 1); focus() }}>上一题</button>
        {pos < rows.length - 1 ? <button className="ms-main" onClick={() => { setPos(pos + 1); focus() }}>下一题 →</button>
          : count < rows.length ? <button className="ms-main" onClick={() => { setPos(rows.findIndex((_, i) => !answers[i])); focus() }}>继续未答题</button>
            : <button className="ms-main" onClick={() => { setPos(0); setAnswers({}); focus() }}>重新练习</button>}
      </div>
    </section>}
  </>
}
