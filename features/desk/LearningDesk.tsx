'use client'
import IntentLink from '@/components/ui/IntentLink'
import { useBank, useNotes, usePrepare } from './useDeskData'
import { lazy, Suspense, useEffect, useState, type ReactNode } from 'react'
import { ArrowLeft, CalendarDays, History as HistoryIcon, Mountain, NotebookText, PencilLine } from 'lucide-react'
import type { SavedEntry } from '../study-records/model'
import History from './History'
import type { PlannedTask } from '../study-plan/planner'
import { type Question } from '../questions/model'
import { WorkspaceDialogs } from '../notes/WorkspaceDialogs'
import { bankViews, labels, parseView, type Go, type View, type Target } from './model'
import { Dialog, LinkNote, NewQuestion, type Conversion } from './Tools'
import { useStudySync } from './useStudySync'
import s from './desk.module.css'

const loadNotes=()=>import('../notes/Notes')
const loadBank=()=>import('../questions/QuestionBank')
const LazyNotes=lazy(loadNotes)
const LazyBank=lazy(loadBank)

function prepareView(view:View) {
  // Speculative imports can fail offline. Let React retry when the view opens.
  if(view==='notes')void loadNotes().catch(()=>{})
  if(bankViews.includes(view))void loadBank().catch(()=>{})
}

type Props={
  owner:number; bank?:Question[]|null; start?:string; today:string
  records?:SavedEntry[]|null
  tasks:(practice:(task:PlannedTask)=>void)=>ReactNode
}
const icons={home:CalendarDays,notes:NotebookText,practice:PencilLine}

export default function LearningDesk({owner,bank:initial,start,today,tasks,records}:Props) {
  const [target,show]=useState<Target>(()=>({view:parseView(start)}))
  const {view}=target
  const [seen,visit]=useState<View[]>([view])
  const [task,assign]=useState<PlannedTask>()
  const [convert,draft]=useState<Conversion>()
  const [pair,link]=useState<Question>()
  const [lastBank,remember]=useState<View>(bankViews.includes(view)?view:'bank')
  const [historyOpen,openHistory]=useState(false)
  const prepared=usePrepare(initial===undefined)
  const needNotes=prepared||historyOpen||seen.some(v=>v!=='home')
  const needBank=prepared||historyOpen||seen.some(v=>bankViews.includes(v))
  const {session,entries,setEntries,error,retry}=useNotes(owner,needNotes)
  const {questions,update,ready:bank,stale}=useBank(owner,initial,needBank)
  const [Notes,setNotes]=useState<typeof import('../notes/Notes').default | typeof LazyNotes>(()=>LazyNotes)
  const [Bank,setBank]=useState<typeof import('../questions/QuestionBank').default | typeof LazyBank>(()=>LazyBank)
  const {links,link:associate,stats,grade,pending,failed,refresh}=useStudySync(owner,today)
  const bankActive=bankViews.includes(view)
  const notesActive=view==='notes'
  // Use the resolved component on the very first click, avoiding a second
  // Suspense fallback for code which is already in the browser.
  useEffect(()=>{
    if(needNotes)void loadNotes().then(m=>setNotes(()=>m.default)).catch(()=>{})
  },[needNotes])
  useEffect(()=>{
    if(needBank)void loadBank().then(m=>setBank(()=>m.default)).catch(()=>{})
  },[needBank])
  useEffect(()=>{
    if(!bank || !Object.keys(links).length)return
    const known=new Set(questions.map(q=>q.id))
    const ids=Object.keys(links).filter(id=>!known.has(id)).slice(0,50)
    if(!ids.length)return
    const c=new AbortController()
    void fetch('/api/admin/desk-sync',{method:'POST',headers:{'Content-Type':'application/json'},
      body:JSON.stringify({owner,type:'questions',ids}),signal:c.signal})
      .then(async response=>{
        if(!response.ok)return
        const {items}:{items:Question[]}=await response.json()
        if(!c.signal.aborted && items.length)update(prev=>[...items.filter(q=>!prev.some(p=>p.id===q.id)),...prev])
      }).catch(()=>{ /* Retry on the next sync. */ })
    return ()=>c.abort()
  },[links,owner,bank,questions,update])
  function navigate(next:Target) {
    openHistory(false)
    show(next)
    if(bankViews.includes(next.view))remember(next.view)
    visit(prev=>prev.includes(next.view)?prev:[...prev,next.view])
  }
  const go:Go=(view,data)=>{
    navigate({view,...data})
    if(view!=='home' && target.view!==view)void refresh()
    const url=view==='home'?'/study':'/study?view='+view
    if(location.pathname+location.search+location.hash!==url)history.pushState(null,'',url)
    if(window.scrollY)window.scrollTo({top:0,behavior:'instant'})
  }
  useEffect(()=>{
    function restore(){
      const query=new URLSearchParams(location.search)
      navigate({view:query.get('mode')==='practice'?'practice':parseView(query.get('view'))})
    }
    window.addEventListener('popstate',restore)
    return ()=>window.removeEventListener('popstate',restore)
  },[])

  const summary=<span className={s.stats} role="status">
    今日已刷 <strong>{stats?.count??'–'}</strong> 道，答对 <strong>{stats?.correct??'–'}</strong> 道
    {pending>0 && <small>{pending} 条待同步</small>}
  </span>
  return <div className={s.shell}>
    <header className={s.bar}>
      <div className={s.brand}><Mountain/><span>知屿</span></div>
      <nav aria-label="学习导航">
        {(Object.keys(icons) as Array<keyof typeof icons>).map(key=>{
          const Icon=icons[key]
          const active=key==='practice'?bankActive:key===view
          const destination=key==='practice'?lastBank:key
          const prepare=()=>prepareView(destination)
          return <button key={key} aria-current={active?'page':undefined}
            onPointerEnter={prepare} onFocus={prepare}
            onClick={()=>go(destination)}><Icon/>{labels[key]}</button>
        })}
      </nav>
      <div className={s.utilities}>
        <button aria-label="历史记录" title="历史记录" onClick={()=>openHistory(true)}><HistoryIcon/><span>历史记录</span></button>
        <IntentLink href="/" aria-label="返回博客" title="返回博客"><ArrowLeft/><span>返回博客</span></IntentLink>
      </div>
    </header>
    <main className={s.content} data-view={view}>
      {failed && <p role="alert">关联和刷题统计暂未同步，联网后将自动重试。<button onClick={()=>void refresh()}>重试</button></p>}
      {error && view!=='home' && <p role="alert">笔记读取失败 · {error} <button onClick={retry}>重试</button></p>}
      <div className={s.tasks} hidden={view!=='home'}>{tasks(t=>{assign(t);go('bank',{task:true})})}</div>
      {(seen.includes('notes') || (prepared && Notes!==LazyNotes)) && <div className={s.notesFrame} hidden={!notesActive}>
        <Suspense fallback={<p role="status">正在打开笔记…</p>}>
          {session?<WorkspaceDialogs><Notes {...session} desk={{target,active:notesActive&&!convert&&!historyOpen,go,
            setEntries,add:(note,text,index)=>draft({note,text,index}),linked:id=>questions.filter(q=>links[q.id]===id)}}/></WorkspaceDialogs>
            :!error && <p role="status">正在打开笔记…</p>}
        </Suspense>
      </div>}
      {bank && (seen.some(v=>bankViews.includes(v)) || (prepared && Bank!==LazyBank)) && <div hidden={!bankActive}>
        <Suspense fallback={<p role="status">正在打开题库…</p>}>
          <Bank initial={questions} owner={owner} startPractice={false} update={update}
            desk={{active:bankActive&&!pair&&!historyOpen,target,go,task,summary,clearTask:()=>assign(undefined),grade,link,
              linked:id=>links[id]?{id:links[id],title:entries?.find(n=>n.id===links[id])?.title}:undefined}}/>
        </Suspense>
      </div>}
      {bank===undefined && bankActive && <p role="status">正在打开题库…</p>}
      {stale && bank && bankActive && <p role="status">正在使用本地题库，暂未同步。</p>}
      {bank===false && bankActive && <p role="alert">题库暂时不可用。<button onClick={()=>location.reload()}>重新加载</button></p>}
    </main>
    {historyOpen && <History owner={owner} records={records} entries={entries} questions={bank?questions:null} view={view}
      notesError={error} close={()=>openHistory(false)} go={go}/>}
    {pair && <Dialog title="关联笔记" close={()=>link(undefined)}>
      <LinkNote entries={entries} item={pair} current={links[pair.id]} select={async id=>{
        await associate(pair.id,id)
        link(undefined)
      }}/>
    </Dialog>}
    {convert && <NewQuestion source={convert} owner={owner} enabled={!!bank} close={()=>draft(undefined)} saved={row=>{
      update(prev=>[row,...prev]);void refresh();draft(undefined);go('bank',{id:row.id})
    }}/>}
  </div>
}
