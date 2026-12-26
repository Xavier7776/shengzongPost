import { useEffect, useRef, useState, type ReactNode } from 'react'
import { ArrowUpRight, X } from 'lucide-react'
import { message, request } from '../notes/client'
import type { Entry, Saved } from '../notes/model'
import type { Hit } from '../notes/collection-model'
import type { Turn } from '../notes/workspace'
import type { SavedEntry } from '../study-records/model'
import type { PlannedDay } from '../study-plan/planner'
import { parseDraft, type Question } from '../questions/model'
import { save } from '../questions/client'
import type { Go } from './model'
import s from './desk.module.css'

export function Dialog({title,children,close,drawer=false,locked=false}:{
  title:string; children:ReactNode; close:()=>void; drawer?:boolean; locked?:boolean
}) {
  const ref=useRef<HTMLDialogElement>(null)
  useEffect(()=>{
    const modal=ref.current!
    modal.showModal()
    modal.querySelector<HTMLElement>('input,textarea')?.focus()
    return ()=>modal.close()
  },[])
  return <dialog className={s.dialog} ref={ref} aria-label={title} data-drawer={drawer}
    onCancel={e=>{e.preventDefault();if(!locked)close()}}>
    <header><h2>{title}</h2><button disabled={locked} aria-label="关闭" onClick={close}><X/></button></header>
    {children}
  </dialog>
}

function filter(query:string) {
  const words=query.trim().toLowerCase().split(/\s+/)
  return (...values:(string|undefined)[])=>{
    const text=values.join(' ').toLowerCase()
    return words.every(word=>text.includes(word))
  }
}
export function Finder({owner,entries,questions,records,schedule,go,date}:{
  owner:number; entries?:Entry[]; questions:Question[]; records?:SavedEntry[]|null
  schedule:Map<string,PlannedDay>; go:Go; date:(d:string)=>void
}) {
  const [query,edit]=useState('')
  const [hits,found]=useState<Hit[]>([])
  const [error,warn]=useState('')
  useEffect(()=>{
    if(!query.trim() || !entries?.length)return
    const c=new AbortController()
    const timer=setTimeout(()=>{
      void request<Hit[]>('/library',{owner,type:'search',query},c.signal)
        .then(result=>{if(!c.signal.aborted)found(result)}).catch(e=>{if(!c.signal.aborted)warn(message(e))})
    },280)
    return ()=>{clearTimeout(timer);c.abort()}
  },[query,owner,entries])
  const match=filter(query)
  const excerpts=new Map(hits.map(h=>[h.id,h]))
  const notes=entries?.filter(n=>excerpts.has(n.id)||match(n.title,n.folder,...(n.tags??[]))).slice(0,12)??[]
  const items=questions.filter(q=>match(q.q,q.a,q.c,q.project)).slice(0,12)
  const tasks=Array.from(schedule).flatMap(([day,row])=>row.tasks.filter(t=>match(day,t.title)).map(t=>({day,t}))).slice(0,8)
  const history=records?.filter(r=>match(r.title,r.note,r.date)).slice(0,8)??[]
  return <>
    <input type="search" placeholder="笔记、题目、未来 30 天计划和学习记录" aria-label="搜索内容" maxLength={160}
      value={query} onChange={e=>{edit(e.target.value);found([]);warn('')}}/>
    {error && <p role="alert">笔记全文搜索失败 · {error}</p>}
    <div className={s.results}>
      {notes.map(n=><button key={n.id} onClick={()=>go('notes',{id:n.id,quote:excerpts.get(n.id)?.quote})}>
        <small>笔记</small><span>{n.title||'未命名笔记'}<small>{excerpts.get(n.id)?.excerpt||n.folder}</small></span></button>)}
      {items.map(q=><button key={q.id} onClick={()=>go('bank',{id:q.id})}><small>题库</small><span>{q.q||q.c||'图片题'}</span></button>)}
      {tasks.map(({day,t})=><button key={day+t.id} onClick={()=>date(day)}><small>计划</small><span>{day} · {t.title}</span></button>)}
      {history.map(r=><button key={r.id} onClick={()=>date(r.date)}><small>记录</small><span>{r.date} · {r.title}</span></button>)}
      {!notes.length && !items.length && !tasks.length && !history.length && <p>暂无匹配内容</p>}
    </div>
  </>
}

export function LinkNote({entries,item,current,select}:{
  entries?:Entry[]; item:Question; current?:string; select:(id?:string)=>void
}) {
  const [query,search]=useState('')
  const match=filter(query)
  return <>
    <p>{item.q.slice(0,100)||'图片题'} · 关联仅保存在当前浏览器</p>
    <input type="search" aria-label="查找笔记" placeholder="查找笔记标题或文件夹" value={query} onChange={e=>search(e.target.value)}/>
    {current && <button className={s.text} onClick={()=>select()}>解除关联</button>}
    <div className={s.results}>
      {entries?.filter(n=>match(n.title,n.folder)).map(n=><button key={n.id} onClick={()=>select(n.id)}>
        <span>{n.title||'未命名笔记'}<small>{n.folder}</small></span>{n.id===current?'已关联':<ArrowUpRight/>}</button>)}
      {!entries?.length && <p>暂无可用笔记</p>}
    </div>
  </>
}

export type Conversion={note:Saved;text:string;index?:number}
export function NewQuestion({source,owner,enabled,close,saved}:{
  source:Conversion;owner:number;enabled:boolean;close:()=>void;saved:(row:Question)=>void
}) {
  const {note,text,index}=source
  const quiz=note.quiz[index??0]
  const [q,ask]=useState(quiz?.question||'如何理解「'+(note.title||'这篇笔记')+'」？')
  const [a,answer]=useState(quiz?.answer||text.slice(0,32000))
  const [busy,lock]=useState(false)
  const [error,warn]=useState('')
  async function submit(){
    const draft=parseDraft({q:q.trim(),a:a.trim(),c:note.folder.slice(0,50)||'笔记自测',project:'知屿笔记'})
    if(!draft || busy)return
    lock(true)
    try{saved(await save(owner,draft))}
    catch(e){warn(message(e));lock(false)}
  }
  return <Dialog title="转为题目" close={close} locked={busy}>
    <p>{enabled?'保存到「知屿笔记」项目，并在本机关联原笔记。':'题库暂时不可用，请稍后再试。'}</p>
    <label>题目<textarea rows={3} maxLength={8000} value={q} onChange={e=>ask(e.target.value)}/></label>
    <label>答案<textarea rows={7} maxLength={32000} value={a} onChange={e=>answer(e.target.value)}/></label>
    {error && <p role="alert">{error}</p>}
    <div className={s.actions}><button onClick={close} disabled={busy}>取消</button>
      <button className={s.blue} disabled={!enabled||busy||!q.trim()||!a.trim()} onClick={()=>void submit()}>{busy?'正在保存…':'保存到题库'}</button></div>
  </Dialog>
}

export function Assistant({owner,context,available,go}:{owner:number;context?:string;available:boolean;go:Go}) {
  const [draft,edit]=useState(context?'结合我的笔记，帮我梳理这个问题的要点和易错点。\n'+context.slice(0,540):'')
  const [thread,setThread]=useState<string>()
  const [turns,add]=useState<Turn[]>([])
  const [busy,lock]=useState(false)
  const [error,warn]=useState('')
  async function send(){
    if(!draft.trim() || busy)return
    lock(true);warn('')
    try {
      const result=await request<{id:string;message:Turn}>('/learn',{owner,type:'ask',id:null,range:'all',question:draft.trim(),thread,turns:turns[0]?.seq})
      setThread(result.id);add([result.message,...turns]);edit('')
    }catch(e){warn(message(e))}
    finally{lock(false)}
  }
  return <>
    <p>{available?'发送后，AI 将根据问题和相关笔记片段作答。对话保存在笔记问答历史中。':'笔记问答暂不可用。'}</p>
    <textarea aria-label="向 AI 提问" maxLength={600} rows={5} value={draft} disabled={busy} onChange={e=>edit(e.target.value)} placeholder="从我的笔记中查找…"/>
    <div className={s.actions}><button onClick={()=>go('plan')}>查看学习计划</button>
      <button className={s.blue} disabled={!available||!draft.trim()||busy} onClick={()=>void send()}>{busy?'正在回答…':'发送问题'}</button></div>
    {error && <p role="alert">{error}</p>}
    {turns.map(t=><article key={t.seq}><strong>{t.question}</strong><p>{t.answer}</p>
      {t.sources.map((n,i)=><button className={s.text} key={i} onClick={()=>go('notes',{id:n.id,quote:n.quote})}>{n.title||'查看来源'}</button>)}
    </article>)}
  </>
}
