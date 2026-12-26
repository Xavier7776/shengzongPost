'use client'

import { useRef, useState, type ReactNode } from 'react'
import { diagnose, type Report } from './analysis'

export const sample = '我在档案管理平台项目中担任项目经理，合同周期为 6 个月。\n联调时发现接口口径不一致，导致验收延期。\n我组织团队召开评审会，明确责任人，建立接口核对清单。\n复测显示错误数量从 23 条降至 2 条。'
export default function EssayForm({ extras }: { extras?: (r: Report) => ReactNode }) {
  const [text, setText] = useState('')
  const [topic, setTopic] = useState('')
  const [report, setReport] = useState<Report>()
  const [error, setError] = useState('')
  const result = useRef<HTMLElement>(null)
  const input = useRef<HTMLTextAreaElement>(null)
  const limit = extras ? 12000 : 800
  function reset(value: string) {
    setText(value)
    setReport(undefined)
    setError('')
  }
  return <>
    <form className="ms-editor" aria-label="论文结构诊断" autoComplete="off" onSubmit={e => {
      e.preventDefault()
      if ((text.match(/[\u4e00-\u9fa5]/g) || []).length < 20 || text.length > limit) {
        setError('请至少填写 20 个汉字，总长度不超过 ' + limit + ' 字符。')
        input.current?.focus()
        return
      }
      setReport(diagnose(text, topic))
      requestAnimationFrame(() => result.current?.focus())
    }}>
      <div className="ms-row"><h2>检查你的草稿</h2>
        <button type="button" className="ms-lite" onClick={() => { reset(sample); setTopic('接口、风险') }}>填入示例</button>
      </div>
      <label htmlFor="keywords">题目关键词（选填）</label>
      <input id="keywords" name="topic" maxLength={100} value={topic} placeholder="例如 风险、沟通、进度"
        onChange={e => { setTopic(e.target.value); setReport(undefined) }} />
      <label htmlFor="draft">中文草稿（必填）</label>
      <p id="essay-help">每段另起一行，至少 20 个汉字。请先去除姓名、单位和客户信息。</p>
      <textarea ref={input} name="draft" id="draft" required spellCheck={false} rows={8} value={text}
        aria-invalid={!!error} aria-describedby="essay-help essay-error" placeholder="从一段真实的项目经历开始……"
        onChange={e => reset(e.target.value)} />
      <div className="ms-row"><small>{text.length} / {limit} 字符</small>
        <button type="button" className="ms-lite" onClick={() => {reset(''); setTopic('')}}>清空</button>
      </div>
      <div role="alert" id="essay-error">{error}</div>
      <button type="submit" className="ms-main">生成诊断报告　→</button>
    </form>
    {report && <section tabIndex={-1} ref={result} className="ms-result" aria-label="诊断报告">
      <h2>这篇草稿写到了什么？</h2>
      <p>{report.count} 个非空字符 · {report.paragraphs} 段 · {report.sentences.length} 句</p>
      <div className="ms-bars">{report.roles.map(({ role, count }) =>
        <div key={role} data-empty={!count}><b>{count}</b>{role}</div>)}</div>
      <h3>优先修改</h3>
      <ol>{report.tips.map(t => <li key={t}>{t}</li>)}</ol>
      <h3>逐句核对</h3>
      <p>模型只推测句子作用。数字和关键词按原文匹配，请结合上下文自行核实。</p>
      {report.sentences.slice(0, extras ? undefined : 3).map((t, i) =>
        <article key={i}><strong>第 {t.paragraph} 段 · {t.role}</strong>
          <blockquote>{t.text}</blockquote><p>{t.tip}</p></article>)}
      {!extras && report.sentences.length > 3 && <p>体验版展示前 3 句，结构统计已覆盖本次输入的全文。</p>}
      {extras?.(report)}
    </section>}
  </>
}
