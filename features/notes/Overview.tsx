import { useCallback, useEffect, useRef, useState } from 'react'
import { ArrowRight, BookMarked, CircleCheck, Clock3, Route, CalendarDays, Check, ChevronRight, Circle, LoaderCircle, RefreshCw } from 'lucide-react'
import type { Entry } from './model'
import { thumbnailUrl, message, request } from './client'
import { grades } from './learning'
import type { Overview as Data, Step } from './insights'
import s from './notes.module.css'
import o from './overview.module.css'

const views=['知识总结','薄弱点','学习路径'] as const
type View=typeof views[number]
type Props = { previousRef:React.RefObject<{entries:Entry[];version:string;data:Data}|undefined>; initial?:Data; consume:(value:undefined)=>void; entries:Entry[]; browse:()=>void; view:View; setView:(value:View)=>void; shortcuts:React.ReactNode; owner:number; ai:boolean; version:string; busy:boolean; count:number; review:()=>void
  jump:(id:string,quote?:string)=>void; create:()=>void; upload:()=>void }
const today = new Intl.DateTimeFormat('zh-CN',{month:'long',day:'numeric',weekday:'long',timeZone:'Asia/Shanghai'})
const generatedTime=new Intl.DateTimeFormat('zh-CN',{month:'long',day:'numeric',hour:'2-digit',minute:'2-digit',timeZone:'Asia/Shanghai'})

export default function Overview({previousRef,initial,consume,entries,browse,view,setView,shortcuts,owner,ai,version,busy,count,review,jump,create,upload}:Props) {
  // The overview supplied by the session is ready for the very first paint.
  const firstOverview=useRef(initial)
  const [data,set]=useState<Data|undefined>(initial)
  const [error,warn]=useState('')
  const [generating,work]=useState(false)
  const [saving,save]=useState(false)
  const key='study.summary.'+owner
  const [auto,toggle]=useState(()=>{
    try {return ai && localStorage.getItem(key)==='on'} catch {return false}
  })
  const paused=auto && busy
  const active=useRef<AbortController|null>(null)
  const load=useCallback(async (type:'read'|'generate'|'refresh',signal:AbortSignal)=>{
    work(type!=='read')
    warn('')
    try {
      const result=await request<Data>('/insights',{owner,type},signal)
      if(!signal.aborted) {
        previousRef.current={entries,version,data:result}
        set(result)
      }
      return result
    } catch(err) { if(!signal.aborted) warn(message(err)) }
    finally { if(!signal.aborted) work(false) }
  },[owner,entries,version,previousRef])
  useEffect(()=>{
    const controller=new AbortController()
    active.current=controller
    const {signal}=controller
    void Promise.resolve().then(()=>{
      if(signal.aborted) return
      const first=firstOverview.current
      if(!first) {
        const last=previousRef.current
        if(last?.entries===entries && last.version===version)set(last.data)
        return load('read',signal)
      }
      previousRef.current={entries,version,data:first}
      firstOverview.current=undefined
      consume(undefined)
      return first
    }).then(result=>{
      if (result?.covered && !result.generated && auto && !paused && !signal.aborted) void load('generate',signal)
    })
    return ()=>controller.abort()
  },[load,auto,version,paused,entries,previousRef,consume])
  async function mark(step:Step) {
    save(true)
    try {
      await request('/insights',{type:'step',owner,id:step.id,revision:step.revision,done:!step.done})
      previousRef.current=undefined
      set(prev=>prev && {...prev,path:prev.path.map(n=>n.id===step.id?{...n,done:!n.done}:n)})
    } catch(err) {warn(message(err))}
    finally {save(false)}
  }
  function enable() {
    try { localStorage.setItem(key,auto?'off':'on') } catch { /* keep the session preference */ }
    toggle(!auto)
  }
  const finished=data?.path.filter(n=>n.done).length ?? 0
  const summary=view==='知识总结'
  return <div className={o.page}>
    <div className={o.intro}>
      <div><small><CalendarDays/>{today.format(new Date()).replace('星期',' · 星期')}</small><h1>今日学习</h1></div>
      <button className={s.primary} onClick={review} disabled={busy}>开始复习<ArrowRight/></button>
    </div>
    <div className={o.stats}>
      <button onClick={browse} title="打开全部笔记"><span>笔记总数<BookMarked aria-hidden="true"/></span><strong>{count}</strong></button>
      <button onClick={review} title="查看今日计划"><span>今日已练<CircleCheck aria-hidden="true"/></span><strong>{data?.completed ?? '–'}<small> / {data?.goal ?? '–'}</small></strong></button>
      <button onClick={review} title="打开复习"><span>待复习<Clock3 aria-hidden="true"/></span><strong>{data?.due ?? '–'}</strong></button>
      <button onClick={()=>setView('学习路径')} title="查看学习路径"><span>路径进度<Route aria-hidden="true"/></span><strong>{data?finished:'–'}<small> / {data?.path.length ?? '–'}</small></strong></button>
    </div>
    {shortcuts && <nav aria-label="常用功能" className={o.quick}>{shortcuts}</nav>}
    {error && <p role="alert" className={s.error}>{error}<button onClick={()=>void load('read',active.current!.signal)}>重试</button></p>}
    <section>
      <header>
        <nav aria-label="学习概览">{views.map(v=><button key={v} aria-pressed={view===v} onClick={()=>setView(v)}>
          {v}{v==='薄弱点' && !!data?.weak.length && <small>{data.weak.length}</small>}
        </button>)}</nav>
        {ai && view!=='薄弱点' && <div className={o.actions}>
          <button role="switch" aria-checked={auto} title="笔记更新后，在学习主页自动生成总结" onClick={enable}>自动总结<i/></button>
          <button disabled={!data?.covered || busy || generating || saving} title="生成知识总结和学习路径"
            onClick={()=>void load('refresh',active.current!.signal)}>{generating?<LoaderCircle className="animate-spin"/>:<RefreshCw/>}{generating?'生成中':data?.generated?'重新生成':'AI 生成'}</button>
        </div>}
      </header>
      {!data && !error && <p role="status" className={o.note}>正在整理笔记…</p>}
      {summary && data && <>
        {!data.covered && <div className={o.empty}>写一段笔记或粘贴截图，提炼知识要点。
          <div><button onClick={create} disabled={busy}>写笔记</button><button onClick={upload}>上传截图</button></div>
        </div>}
        {data.points.map((p,i)=>{
          const cover=entries.find(n=>n.id===p.id)?.cover
          return <button key={i} className={o.point} disabled={busy} onClick={()=>jump(p.id,p.quote)}>
          <small>{String(i+1).padStart(2,'0')}</small>
          <div><b>{p.title}</b><p>{p.point}</p></div>
          {cover &&
            /* eslint-disable-next-line @next/next/no-img-element -- private note thumbnail */
            <img className={o.cover} src={thumbnailUrl(p.id,cover)} alt="" loading="lazy"/>}
          <ChevronRight/>
        </button>})}
        {!!data.covered && <p className={o.note}>{data.generated?'AI 总结 · '+generatedTime.format(new Date(data.generated)):'原文摘录'}</p>}
      </>}
      {view==='薄弱点' && data && <>
        <p className={o.note}>近 30 天 · 已练 {data.reviewed} 题</p>
        {!data.weak.length && <div className={o.empty}>{data.reviewed?'近期没有持续薄弱的题目。':'完成自测并评分后，这里会显示需要巩固的知识点。'}
          <button onClick={review} disabled={busy}>去复习<ArrowRight/></button></div>}
        {data.weak.map((w,i)=><button key={i} className={o.weak} disabled={busy} onClick={()=>jump(w.id)}>
          <div><b>{w.question}</b><p>{w.title} · 最近 {w.total} 次有 {w.struggles} 次未掌握</p></div>
          <em>{w.last==='good'?'待巩固':grades[w.last]}</em><ChevronRight/>
        </button>)}
      </>}
      {view==='学习路径' && data && <>
        {!data.path.length && <div className={o.empty}>保存第一篇笔记后，这里会推荐下一步练习。</div>}
        {data.path.map((step,i)=><div key={step.id} className={o.step} data-done={step.done}>
          <button title={(step.done?'取消完成':'标记完成')+' · '+step.title} aria-pressed={step.done}
            disabled={busy || generating || saving} onClick={()=>void mark(step)}>{step.done?<Check/>:<Circle/>}</button>
          <button disabled={busy} onClick={()=>jump(step.id)}><div><b>{i+1}. {step.title}</b><p>{step.task}</p><small>{step.reason}</small></div><ChevronRight/></button>
        </div>)}
      </>}
      {view!=='薄弱点' && ai && !!data?.covered && <p className={o.privacy}>生成时会将最多 {data.covered} 篇笔记的标题、目录、片段和相关薄弱题发送给 DeepSeek。</p>}
    </section>
  </div>
}
