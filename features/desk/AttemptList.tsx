import { useEffect, useMemo, useRef, useState } from 'react'
import { ArrowUpRight, ChevronDown } from 'lucide-react'
import type { Question } from '../questions/model'
import type { Go } from './model'
import type { Attempt, PracticeDay } from './sync-model'
import s from './desk.module.css'

async function read(owner:number,body:object,signal:AbortSignal){
  const response=await fetch('/api/admin/desk-sync',{method:'POST',signal,cache:'no-store',
    headers:{'Content-Type':'application/json'},body:JSON.stringify({owner,...body})})
  if(!response.ok)throw Error()
  return response.json()
}

export default function AttemptList({owner,stats,open,toggle,query,questions,go,receive}:{
  owner:number;stats:PracticeDay;open:boolean;toggle:()=>void;query:string
  questions:Question[]|null;go:Go;receive:(q:Question)=>void
}){
  const {day,detailed}=stats
  const [rows,setRows]=useState<Attempt[]>()
  const [wrongOnly,filter]=useState(false)
  const [limit,more]=useState(30)
  const [error,warn]=useState(false)
  const [retry,refresh]=useState(0)
  const [unavailable,notify]=useState(false)
  const opening=useRef<AbortController|null>(null)
  useEffect(()=>{
    if(!open)return
    const c=new AbortController()
    void read(owner,{type:'attempts',day},c.signal).then(data=>{
      if(!c.signal.aborted){setRows(data.attempts);warn(false)}
    }).catch(()=>{if(!c.signal.aborted)warn(true)})
    return ()=>{c.abort();opening.current?.abort()}
  },[open,owner,day,detailed,retry])

  const bank=useMemo(()=>new Map(questions?.map(q=>[q.id,q])),[questions])
  async function jump(row:Attempt){
    opening.current?.abort()
    const c=new AbortController()
    opening.current=c
    notify(false)
    if((bank.get(row.question)?.revision??0)<(row.revision??0)){
      try{
        const {items}=await read(owner,{type:'questions',ids:[row.question],event:row.id},c.signal)
        if(c.signal.aborted)return
        if(!items.length){notify(true);return}
        receive(items[0])
      }catch{if(!c.signal.aborted)notify(true);return}
    }
    go('bank',{id:row.question})
  }

  const visible=rows?.filter(row=>(!wrongOnly||!row.correct) &&
    (day.includes(query)||row.title.toLowerCase().includes(query)))
  return <div className={s.attempts}>
    <div className={s.attemptBar}>
      <button aria-expanded={open} onClick={toggle}><ChevronDown/>作答明细 · {detailed} 次</button>
      {open && !!rows?.some(row=>!row.correct) &&
        <button aria-pressed={wrongOnly} onClick={()=>{filter(!wrongOnly);more(30)}}>只看答错</button>}
    </div>
    {open && <>
      {error?<p role="alert">读取失败。<button onClick={()=>{warn(false);refresh(n=>n+1)}}>重试</button></p>
        :!rows && <p role="status">正在读取作答明细…</p>}
      {unavailable && <p role="alert">暂时无法打开这道题，请稍后再试。</p>}
      {visible?.length===0 && <p>没有匹配的作答。</p>}
      {visible?.slice(0,limit).map(row=><button key={row.id} className={s.attempt} disabled={!row.revision || !questions}
        onClick={()=>void jump(row)} title={row.title}>
        <time>{row.time}</time><b data-correct={row.correct}>{row.correct?'答对':'答错'}</b>
        <span>{row.title}{!row.revision?'（原题已移除）':row.archived?'（已归档）':''}</span>
        {!!row.revision && questions && <ArrowUpRight/>}
      </button>)}
      {visible && visible.length>limit && <button onClick={()=>more(limit+30)}>查看更多作答</button>}
    </>}
  </div>
}
