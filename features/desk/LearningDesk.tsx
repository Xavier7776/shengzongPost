'use client'
import { View as RustView } from '@/shared/rust/View'
import { web } from '@/shared/rust/web'
import { useBank, useNotes, usePrepare } from './useDeskData'
import { lazy, Suspense, useEffect, useState, type ReactNode } from 'react'
import { ArrowLeft, CalendarDays, History as HistoryIcon, Mountain, NotebookText, PencilLine } from 'lucide-react'
import type { SavedEntry } from '../study-records/model'
import History from './History'
import type { PlannedTask } from '../study-plan/planner'
import { type Question } from '../questions/model'
import { WorkspaceDialogs } from '../notes/WorkspaceDialogs'
import { bankViews, parseView, type Go, type View, type Target } from './model'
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
const icons={ home: <CalendarDays/>, notes: <NotebookText/>, practice: <PencilLine/> }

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
  function navigate(next:Target, from?:View) {
    openHistory(false)
    show(next)
    const route=web<{url:string;bank:boolean;refresh:boolean}>('desk.navigate',{next:next.view,current:from})
    if(route.bank)remember(next.view)
    visit(prev=>prev.includes(next.view)?prev:[...prev,next.view])
    return route
  }
  const go:Go=(view,data)=>{
    const {url,refresh:reload}=navigate({view,...data},target.view)
    if(reload)void refresh()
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
  return <RustView view="ui.desk"
    state={{classes:s,current:view,seen,prepared,failed,error,stale,ready:bank,
      notesReady:Notes!==LazyNotes,bankReady:Bank!==LazyBank}}
    onAction={action=>{
      if(action==='history')openHistory(true)
      if(action==='refresh')void refresh()
      if(action==='retry')retry()
      if(action==='reload')location.reload()
    }}
    slots={{
      logo:<Mountain/>,historyIcon:<HistoryIcon/>,back:<ArrowLeft/>,
      navigation:<RustView view="ui.learning" state={{current:view,last:lastBank}} slots={icons}
        onPrepare={id=>prepareView(parseView(id))} onAction={id=>go(parseView(id))}/>,
      tasks:tasks(t=>{assign(t);go('bank',{task:true})}),
      notebook:<Suspense fallback={<p role="status">正在打开笔记…</p>}>
          {session?<WorkspaceDialogs><Notes {...session} desk={{target,active:notesActive&&!convert&&!historyOpen,go,
            setEntries,add:(note,text,index)=>draft({note,text,index}),linked:id=>questions.filter(q=>links[q.id]===id)}}/></WorkspaceDialogs>
            :!error && <p role="status">正在打开笔记…</p>}
        </Suspense>,
      questions:<Suspense fallback={<p role="status">正在打开题库…</p>}>
          <Bank initial={questions} owner={owner} startPractice={false} update={update}
            desk={{active:bankActive&&!pair&&!historyOpen,target,go,task,summary,clearTask:()=>assign(undefined),grade,link,
              linked:id=>links[id]?{id:links[id],title:entries?.find(n=>n.id===links[id])?.title}:undefined}}/>
        </Suspense>,
      dialogs:<>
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
      </>,
    }}/>
}
