import { useEffect, useMemo, useState } from 'react'
import { ArrowUpRight, BookOpen, CheckCircle2, FileText, PencilLine } from 'lucide-react'
import { outcomes, type SavedEntry } from '../study-records/model'
import type { Entry } from '../notes/model'
import type { Question } from '../questions/model'
import type { NightlyReview } from '@/lib/db/study-nightly'
import { chinaDate } from '@/lib/learn/document'
import AttemptList from './AttemptList'
import { Dialog } from './Tools'
import type { Daily, PracticeDay } from './sync-model'
import type { Go, View } from './model'
import s from './desk.module.css'

type Day={ records:SavedEntry[]; notes:Entry[]; questions:Question[]; review?:NightlyReview; stats?:PracticeDay }
type Archive={reviews:NightlyReview[];practice:PracticeDay[]}
const sections=['任务','笔记','刷题'] as const

export function daysOfHistory(records:SavedEntry[],entries:Entry[],questions:Question[],archive?:Archive){
  const days=new Map<string,Day>()
  function day(date:string){
    if(!days.has(date))days.set(date,{records:[],notes:[],questions:[]})
    return days.get(date)!
  }
  for(const record of records)day(record.date).records.push(record)
  for(const note of entries)day(chinaDate(new Date(note.updated))).notes.push(note)
  for(const q of questions)day(q.createdDay||'').questions.push(q)
  for(const review of archive?.reviews??[])day(review.date).review=review
  for(const stats of archive?.practice??[])day(stats.day).stats=stats
  return [...days].sort(([a],[b])=>b.localeCompare(a))
}

export default function History({owner,records,entries,questions,view,close,go,notesError,sync,pending,receive}:{
  sync?:Daily;pending:number;receive:(q:Question)=>void
  owner:number;records?:SavedEntry[]|null;entries?:Entry[];questions:Question[]|null;
  view:View;close:()=>void;go:Go;notesError:string
}){
  const [tab,choose]=useState<typeof sections[number]>(view==='home'?'任务':view==='notes'?'笔记':'刷题')
  const [archive,setArchive]=useState<Archive>()
  const [error,warn]=useState(false)
  const [attempt,retry]=useState(0)
  const [query,search]=useState('')
  const [limit,more]=useState(20)
  const [expanded,expand]=useState<string>()
  const key=query.trim().toLowerCase()
  const filter=tab==='刷题'?key:''
  const [loaded,setLoaded]=useState('')
  useEffect(()=>{
    const c=new AbortController()
    async function read(){
      const response=await fetch('/api/admin/desk-sync',{method:'POST',headers:{'Content-Type':'application/json'},
        body:JSON.stringify({owner,type:'history',query:filter}),signal:c.signal,cache:'no-store'})
      if(!response.ok)throw Error()
      const data=await response.json()
      if(!c.signal.aborted){setArchive(data);setLoaded(filter);warn(false)}
    }
    const timer=setTimeout(()=>void read().catch(()=>{if(!c.signal.aborted)warn(true)}),filter?200:0)
    return ()=>{clearTimeout(timer);c.abort()}
  },[owner,attempt,sync,filter])
  const days=useMemo(()=>daysOfHistory(records??[],entries??[],questions??[],archive),[records,entries,questions,archive])
  const matches=days.flatMap(([date,d])=>{
    const has=(...texts:string[])=>date.includes(key)||texts.join(' ').toLowerCase().includes(key)
    const records=d.records.filter(r=>has(r.title,r.note))
    const review=d.review && has(d.review.analysis?.summary??'',...(d.review.analysis?.blockers??[]),...(d.review.analysis?.nextSteps??[]))?d.review:undefined
    const notes=d.notes.filter(n=>has(n.title,n.folder))
    const questions=d.questions.filter(q=>has(q.q,q.c,q.project,q.a))
    const stats=loaded===filter?d.stats:undefined
    if(!(tab==='任务'?records.length||review:tab==='笔记'?notes.length:questions.length||stats))return []
    return [{date,records,review,notes,questions,stats}]
  })
  const first=matches.find(d=>d.stats?.detailed)?.date
  const loading=tab==='笔记'?!entries&&!notesError:(!archive||loaded!==filter)&&!error
  return <Dialog title="历史记录" focusInput={false} close={close}>
    <div className={s.history}>
      <div className={s.switches}>{sections.map(t=><button key={t} aria-pressed={tab===t}
        onClick={()=>{choose(t);search('');more(20)}}>{t}</button>)}</div>
      <input type="search" maxLength={160} aria-label="查找历史记录" value={query} placeholder="按日期或关键词查找" onChange={e=>{search(e.target.value);expand(undefined);more(20)}}/>
      {tab!=='笔记' && error && <p role="alert">部分历史记录未能加载。<button onClick={()=>{warn(false);retry(n=>n+1)}}>重试</button></p>}
      {tab==='笔记' && notesError && <p role="alert">{notesError}</p>}
      {tab==='任务' && !records && <p>暂时无法读取学习记录。</p>}
      {tab==='刷题' && pending>0 && <p role="status">还有 {pending} 次作答待同步，完成后会自动显示。</p>}
      {tab==='刷题' && !questions && <p>暂时无法读取题库。</p>}
      {loading && <p role="status">正在读取历史记录…</p>}
      {!matches.length && !loading && <p>{key?'没有匹配的记录。':'暂无历史记录。'}</p>}
      {matches.slice(0,limit).map(d=><section key={d.date}>
        <h3>{d.date||'日期未知'}{tab==='笔记' && ' · 更新'}{tab==='刷题' && d.stats &&
          <span>刷题 {d.stats.count} 次 · 答对 {d.stats.correct} · 答错 {d.stats.count-d.stats.correct}</span>}</h3>
        {tab==='任务' && <>
          {d.records.map(r=><div className={s.log} key={r.id}><CheckCircle2/><div><b>{r.title}</b>
            <small>{r.minutes} 分钟 · {outcomes[r.outcome]}</small>{r.note && <p>{r.note}</p>}</div></div>)}
          {d.review && <details><summary>晚间复盘</summary>
            {d.review.analysis?<><p>{d.review.analysis.summary}</p>
              {d.review.analysis.blockers.map((t,i)=><p key={i}>待巩固 · {t}</p>)}
              {d.review.analysis.nextSteps.map((t,i)=><p key={i}>下一步 · {t}</p>)}</>:<p>当天没有复盘内容。</p>}</details>}
        </>}
        {tab==='笔记' && d.notes.map(n=><button key={n.id} onClick={()=>go('notes',{id:n.id})}>
          <FileText/><span>{n.title||'未命名笔记'}</span><ArrowUpRight/></button>)}
        {tab==='刷题' && d.stats && <>
          {d.stats.detailed>0 && <AttemptList owner={owner} stats={d.stats} query={key} questions={questions}
            open={(expanded??first)===d.date} toggle={()=>expand((expanded??first)===d.date?'':d.date)}
            receive={receive} go={go}/>}
          {d.stats.count>d.stats.detailed && <p className={s.legacy}>
            {d.stats.count-d.stats.detailed} 次早期作答仅有统计，无逐题明细。</p>}
        </>}
        {tab==='刷题' && !!d.questions.length && <details open={!!key || !d.stats}>
          <summary>{d.date?'当天新增':'已收录'} {d.questions.length} 道题</summary>
          {d.questions.map(q=><button key={q.id} onClick={()=>go('bank',{id:q.id})}>
            {q.archived?<BookOpen/>:<PencilLine/>}<span>{q.archived?'已归档 · ':''}{q.q||'图片题'}</span><ArrowUpRight/></button>)}
        </details>}
      </section>)}
      {matches.length>limit && <button className={s.text} onClick={()=>more(limit+20)}>查看更早记录</button>}
    </div>
  </Dialog>
}
