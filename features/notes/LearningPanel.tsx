import { useEffect, useState } from 'react'
import { BookOpen, Check, ChevronDown, Link2, Link2Off, Plus, Sparkles } from 'lucide-react'
import { ReviewPlan } from './ReviewPlan'
import type { Today } from './workspace'
import { request } from './client'
import type { Quiz } from './model'
import { duration, grades, interval, type Grade, type Links, type Relation } from './learning'
import s from './notes.module.css'

import { Feedback, useRead, useTask, type Props } from './learning-ui'

export function Related({ owner,book,busy,jump,available,onActivity }: Props) {
  const { id,revision } = book.note
  const [version,bump] = useState(0)
  const [extra,setExtra] = useState<Relation[] | null>(null)
  const { working,error,run } = useTask()
  const links = useRead<Links>(revision ? '/learn?type=links&id='+id : '', revision + ':' + version)
  const {linked = [],related = []} = links.data ?? {}
  const options = book.items.filter(n => n.id !== id && !linked.some(link => link.id === n.id))
  const suggested = [...(extra ?? []),...related.filter(n => !extra?.some(row => row.id === n.id))]
    .filter(n => !linked.some(row => row.id === n.id))
  const disabled = working || busy || !links.data
  function toggle(other:string, enabled:boolean) {
    void run(async signal => {
      await request('/learn',{ type:'link',owner,id,other,enabled },signal)
      onActivity()
      bump(v => v+1)
    })
  }
  function analyze() {
    void run(async signal => {
      await book.flush()
      const data = await request<{links:Relation[]}>('/learn',{ owner,id,type:'suggest' },signal)
      setExtra(data.links)
    })
  }
  function row(n: Relation, saved:boolean) {
    return <div key={n.id} className={s.relation}>
      <button disabled={busy} onClick={() => jump(n.id)}><b>{n.title || '未命名笔记'}</b><small>{n.reason}</small></button>
      <button disabled={disabled} title={saved ? '取消关联' : '建立双向关联'} onClick={() => toggle(n.id,!saved)}>
        {saved ? <Link2Off/> : <Plus/>}
      </button>
    </div>
  }
  if (!id) return <p className={s.hint}>写下第一段内容后，这里会推荐相关笔记。</p>
  return <>
    <h3>双向关联 <small>{linked.length}</small></h3>
    {linked.map(n => row(n,true))}
    <label className={s.linkPicker}><Link2/>手动关联笔记<ChevronDown/>
      <select aria-label="手动关联笔记" value="" disabled={disabled || !options.length}
        onChange={e => toggle(e.target.value,true)}>
        <option disabled value="">选择笔记</option>
        {options.map(n => <option key={n.id} value={n.id}>{n.folder || '未分类'} / {n.title || '未命名笔记'}</option>)}
      </select>
    </label>
    <h3>推荐关联</h3>
    {suggested.map(n => row(n,false))}
    {links.data && !suggested.length && <p className={s.hint}>{options.length ? '暂时没有发现明确的共同概念。' : '有更多笔记后，这里会显示新的关联。'}</p>}
    <Feedback error={error || links.error} loading={working ? '正在处理…' : !links.data ? '查找关联…' : ''}/>
    {available && options.length > 0 && <>
      <button className={s.action} disabled={disabled} onClick={analyze}><Sparkles/>AI 深度关联</button>
      <p className={s.hint}>{extra?.length === 0 ? '没有找到新的明确关联。' : '发送当前正文及候选笔记片段，寻找前置知识、应用和对比。'}</p>
    </>}
  </>
}

export function Review({owner,book,available,busy,jump,onActivity}:Props) {
  const {id,revision} = book.note
  const [range,scope] = useState('plan')
  const only = range==='one'
  const [version,bump] = useState(0)
  const [shown,reveal] = useState('')
  const [notice,say] = useState('')
  const { working,error,run } = useTask()
  const url = only && !id ? '' : '/learn?type=deck' + (only ? '&id='+id : range==='all' ? '&extra=1' : '')
  const {data,error:readError} = useRead<Today>(url,version + ':' + revision)
  const card = data?.cards[0]
  const visible = card && shown === card.id + card.key
  useEffect(() => {
    if (!data) return
    const time = !data.due && data.next ? Math.min(data.next,data.reset) : data.reset
    const timer = setTimeout(() => bump(n => n+1),Math.min(86400000,Math.max(1000,time-Date.now()+200)))
    return () => clearTimeout(timer)
  },[data])
  function grade(value:Grade) {
    if (!card) return
    void run(async signal => {
      await request('/learn',{type:'grade',owner,id:card.id,key:card.key,attempts:card.attempts,grade:value},signal)
      onActivity()
      say('已安排 ' + duration(interval(card.minutes,value)) + '后再复习')
      reveal('')
      bump(n => n+1)
    })
  }
  function generate() {
    void run(async signal => {
      say('')
      await book.flush()
      const existing = book.current.current.quiz.map(q => q.question).join('\n').slice(0,2000)
      const result = await request<{ quiz:Quiz[]; revision:number }>('/learn',{owner,id,type:'quiz',existing},signal)
      const active = book.current.current
      if (signal.aborted || active.id !== id || active.revision !== result.revision) throw new Error('笔记已更改，请重新出题。')
      const quiz = active.quiz.slice()
      const clean = (q:string) => q.replace(/[？?\s]/g,'')
      for (const q of result.quiz) {
        if (quiz.length < 100 && !quiz.some(old => clean(old.question) === clean(q.question))) quiz.push(q)
      }
      if (quiz.length === active.quiz.length) throw new Error('没有生成新题，请补充笔记内容再试。')
      book.update({quiz})
      await book.flush()
      say('已添加 ' + (quiz.length-active.quiz.length) + ' 道自测题')
      scope('one')
      reveal('')
      bump(n => n+1)
    })
  }
  return <>
    <label className={s.mode}>复习范围<select aria-label="复习范围" value={range} disabled={working}
      onChange={e => { scope(e.target.value); say(''); reveal('') }}>
      <option value="plan">今日计划</option><option value="all">全部笔记</option><option value="one">当前笔记</option>
    </select><ChevronDown/></label>
    <Feedback error={error || readError} loading={working ? '正在处理…' : !data && url ? '整理复习计划…' : ''}/>
    {!url && <p className={s.hint}>请先打开一篇笔记。</p>}
    {data && <>
      {range==='plan' ? <ReviewPlan data={data} book={book} owner={owner} disabled={busy || working}
        extra={()=>{scope('all');say('');reveal('')}}
        saved={()=>{onActivity();bump(n=>n+1);reveal('');say('复习计划已更新')}}/> :
        <h3>待复习 {data.due} 题 <small>共 {data.total} 题</small></h3>}
      {card ? <>
        <button className={s.origin} disabled={busy || working} onClick={() => jump(card.id)}><BookOpen/><span>{card.title || '未命名笔记'}</span></button>
        <div className={s.flash}>
          <small>{card.weak ? '薄弱题 · ' : ''}{card.attempts ? '第 ' + (card.attempts+1) + ' 次复习' : '新题'}
            {card.folder && card.folder === data.settings.focus && ' · 重点目录'}</small>
          <b>{card.question}</b>
          {visible && <p>{card.answer}</p>}
        </div>
        {visible ? <div className={s.grades}>{(Object.keys(grades) as Grade[]).map(g =>
          <button key={g} disabled={working || busy} onClick={() => grade(g)}>{grades[g]}<small>{duration(interval(card.minutes,g))}</small></button>
        )}</div> : <button className={s.primary} disabled={working} onClick={() => reveal(card.id+card.key)}>查看答案</button>}
      </> : <div className={s.flash}><Check/><b>{data.total ? '本轮复习完成' : '暂时没有自测题'}</b>
        <small>{range==='plan' && data.forecast[0]>0 ? '今天还有题目稍后到期。' : range==='plan' && data.missed ? '已达到计划上限，还可以继续练习。' : data.total ? '到期后会自动加入队列。' : '选择有正文的笔记，让 AI 帮你出题。'}</small></div>}
      {notice && <p className={s.hint} role="status">{notice}</p>}
      {data.next && <p className={s.hint}>下次复习 · {new Date(data.next).toLocaleString('zh-CN',{month:'numeric',day:'numeric',hour:'2-digit',minute:'2-digit'})}</p>}
    </>}
    {available && id && <><button className={s.action} disabled={busy || working || !revision || book.note.quiz.length >= 100}
      onClick={generate}><Sparkles/>用当前笔记出题</button>
      <p className={s.hint}>发送当前正文和已有题目，新题会加入笔记自测。</p></>}
  </>
}
