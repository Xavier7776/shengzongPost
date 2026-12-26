'use client'
import Link from 'next/link'
import { lazy, Suspense, useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { ArrowLeft, BarChart3, BookOpen, CalendarDays, ClipboardCheck, Ellipsis, Flag, FlaskConical, Focus, House, ImageIcon, Layers, Moon, Mountain, Network, NotebookText, PanelLeft, PencilLine, Search, Settings, Sparkles, SquareX } from 'lucide-react'
import FocusTimer from '@/shared/ui/FocusTimer'
import type { SavedEntry } from '../study-records/model'
import { addDays, type StudyPlan } from '../study-plan/model'
import { planSchedule, type PlannedTask } from '../study-plan/planner'
import { experimentProject, validId, type Question } from '../questions/model'
import { WorkspaceDialogs } from '../notes/WorkspaceDialogs'
import type { Session } from '../notes/NotesWorkspace'
import type { Entry } from '../notes/model'
import type { Overview } from '../notes/insights'
import { message, request } from '../notes/client'
import { bankViews, labels, notesViews, parseView, practiceKey, practiceStats, type Go, type View, type Target } from './model'
import Dashboard, { Summary } from './Dashboard'
import { Assistant, Dialog, Finder, LinkNote, NewQuestion, type Conversion } from './Tools'
import s from './desk.module.css'

const Notes=lazy(()=>import('../notes/Notes'))
const Bank=lazy(()=>import('../questions/QuestionBank'))
const Experiments=lazy(()=>import('../questions/ExperimentResults'))
const Exams=lazy(()=>import('./Exams'))

type Props={
  owner:number; bank:Question[]|null; start?:string; today:string; records?:SavedEntry[]|null
  snapshot:StudyPlan; disabled:boolean
  plan:ReactNode; guide:ReactNode; nightly:ReactNode; journal:ReactNode
  chooseDate:(day:string)=>void; record:(task:PlannedTask)=>void
}
const icons={home:House,plan:CalendarDays,records:BarChart3,nightly:Moon,notes:NotebookText,
  graph:Network,path:Flag,capture:ImageIcon,bank:Layers,practice:PencilLine,mistakes:SquareX,
  exams:ClipboardCheck,experiments:FlaskConical,guide:BookOpen,settings:Settings}
const groups:View[][]=[['home','plan','records','nightly'],['notes','graph','path'],['bank','practice','mistakes','exams'],['capture','experiments','guide']]
const short={home:'首页',plan:'计划',notes:'笔记',bank:'题库'}
const china=new Intl.DateTimeFormat('sv-SE',{timeZone:'Asia/Shanghai'})

function useNotes(owner:number) {
  const [session,open]=useState<Session>()
  const [entries,setEntries]=useState<Entry[]>()
  const [overview,report]=useState<Overview>()
  const [error,warn]=useState('')
  const [attempt,retry]=useState(0)
  const [revision,refresh]=useState(0)
  useEffect(()=>{
    const c=new AbortController()
    void request<Session>('/session?home=1',{},c.signal).then(data=>{
      if(c.signal.aborted)return
      if(data.owner!==owner)throw Error('登录账号已变化，请刷新工作台。')
      open(data);setEntries(data.entries);report(data.overview)
    }).catch(e=>{if(!c.signal.aborted)warn(message(e))})
    return ()=>c.abort()
  },[owner,attempt])
  useEffect(()=>{
    if(!session || (session.overview && entries===session.entries && !revision))return
    const c=new AbortController()
    const delay=setTimeout(()=>{
      void request<Overview>('/insights',{owner,type:'read'},c.signal)
        .then(data=>{if(!c.signal.aborted)report(data)}).catch(()=>{if(!c.signal.aborted)report(undefined)})
    },450)
    return ()=>{clearTimeout(delay);c.abort()}
  },[entries,owner,revision,session])
  return {session,entries,setEntries,overview,error,retry:()=>{warn('');retry(n=>n+1)},refresh:()=>refresh(n=>n+1)}
}

export default function LearningDesk(props:Props) {
  const {owner,bank,start,today,records,snapshot,disabled}=props
  const [target,show]=useState<Target>(()=>({view:parseView(start)}))
  const {view}=target
  const [seen,visit]=useState<View[]>([view])
  const [popup,pop]=useState<'search'|'menu'|'ai'|null>(null)
  const [compact,collapse]=useState(false)
  const clock=useRef<{show:()=>void}>(null)
  const [task,assign]=useState<PlannedTask>()
  const [questions,update]=useState(()=>bank?.filter(q=>q.project!==experimentProject)??[])
  const [currentQuestion,question]=useState('')
  const [currentNote,note]=useState('')
  const [convert,draft]=useState<Conversion>()
  const [pair,link]=useState<Question>()
  const [links,setLinks]=useState<Record<string,string>>({})
  const [storageError,warn]=useState(false)
  const [stats,score]=useState({count:0,correct:0})
  const statsKey=practiceKey(owner,today)
  const linkKey='zhiyu.links.v1.'+owner
  const {session,entries,setEntries,overview,error,retry,refresh}=useNotes(owner)
  const schedule=useMemo(()=>planSchedule(snapshot,today,addDays(today,29),today,records??[]),[snapshot,today,records])
  const day=schedule.get(today)!
  const notesActive=notesViews.includes(view), bankActive=bankViews.includes(view)
  const dialogOpen=!!(popup || pair || convert)
  function navigate(next:Target) {
    show(next)
    visit(prev=>prev.includes(next.view)?prev:[...prev,next.view])
    pop(null)
  }
  const go:Go=(view,data)=>{
    navigate({view,...data})
    const url=view==='home'?'/study':'/study?view='+view
    if(location.pathname+location.search+location.hash!==url)history.pushState(null,'',url)
    window.scrollTo({top:0,behavior:'instant'})
  }
  useEffect(()=>{
    function restore() {
      const hash=location.hash.slice(1)
      const query=new URLSearchParams(location.search)
      const view=hash.startsWith('study-embedded')?'guide':hash==='study-nightly'?'nightly':
        /^study-(history|records|overview)$/.test(hash)?'records':query.get('mode')==='practice'?'practice':parseView(query.get('view'))
      navigate({view})
      if(hash)requestAnimationFrame(()=>document.getElementById(hash)?.scrollIntoView?.())
    }
    function keys(e:KeyboardEvent) {
      if((e.metaKey||e.ctrlKey) && e.key.toLowerCase()==='k' && !document.querySelector('dialog[open]')){
        e.preventDefault();pop('search')
      }
    }
    if(location.hash)restore()
    window.addEventListener('popstate',restore)
    window.addEventListener('hashchange',restore)
    window.addEventListener('keydown',keys)
    return ()=>{window.removeEventListener('popstate',restore);window.removeEventListener('hashchange',restore);window.removeEventListener('keydown',keys)}
  },[])
  useEffect(()=>{
    function restorePreferences(){
      try {
        collapse(localStorage.getItem('zhiyu.compact')==='1')
        const saved=JSON.parse(localStorage.getItem(linkKey)??'{}')
        setLinks(Object.fromEntries(Object.entries(saved).filter(([q,n])=>validId(q)&&validId(n))) as Record<string,string>)
      }catch{warn(true)}
    }
    restorePreferences()
    window.addEventListener('storage',restorePreferences)
    return ()=>window.removeEventListener('storage',restorePreferences)
  },[linkKey])
  useEffect(()=>{
    function read(){score(practiceStats(statsKey))}
    read()
    window.addEventListener('storage',read)
    return ()=>window.removeEventListener('storage',read)
  },[statsKey])
  function grade(correct:boolean) {
    const next={count:stats.count+1,correct:stats.correct+Number(correct)}
    score(next)
    try{localStorage.setItem(statsKey,JSON.stringify(next))}catch{warn(true)}
  }
  function associate(id:string,note?:string) {
    const next={...links}
    if(note)next[id]=note
    else delete next[id]
    setLinks(next);link(undefined)
    try{localStorage.setItem(linkKey,JSON.stringify(next))}catch{warn(true)}
  }
  function toggle() {
    collapse(!compact)
    try{localStorage.setItem('zhiyu.compact',compact?'0':'1')}catch{warn(true)}
  }
  function date(d:string) {props.chooseDate(d);go('plan')}
  const summary={today,records,day,stats,go,overview}
  const context=notesActive ? entries?.find(n=>n.id===currentNote)?.title : bankActive ? currentQuestion : ['home','plan','nightly'].includes(view) ? day.tasks[0]?.title : undefined
  function tab(v:View,mobile=false) {
    const Icon=icons[v]
    return <button key={v} aria-current={v===view?'page':undefined} title={labels[v]} onClick={()=>go(v)}><Icon/>
      <span>{mobile?short[v as keyof typeof short]:labels[v]}</span></button>
  }
  const menu=<nav className={s.menu} aria-label="学习导航">
    {groups.map(group=><div key={group[0]}>{group.map(v=>v==='home'?<div key={v}>{tab(v)}
      <button title="专注自习室" onClick={()=>{pop(null);clock.current?.show()}}><Focus/><span>专注自习室</span></button></div>:tab(v))}</div>)}
    <div>{tab('settings')}<Link href="/" prefetch={false} title="返回博客"><ArrowLeft/><span>返回博客</span></Link></div>
  </nav>
  return <div className={s.shell} data-compact={compact}>
    <aside className={s.sidebar}>
      <button className={s.brand} onClick={()=>go('home')} title="知屿"><Mountain/><span>知屿</span></button>{menu}
    </aside>
    <div className={s.main}>
      <header className={s.bar}>
        <button className={s.toggle} onClick={toggle} title={compact?'展开菜单':'收起菜单'}><PanelLeft/></button>
        <h1>{labels[view]}</h1>
        <button onClick={()=>pop('search')} className={s.search} aria-label="全局搜索"><Search/><span>搜索笔记、题目、学习计划和记录</span><kbd>Ctrl K</kbd></button>
        <FocusTimer compact ref={clock}/>
        <button onClick={()=>pop('ai')} className={s.ai} aria-label="AI 助手"><Sparkles/><span>AI 助手</span></button>
      </header>
      <main className={s.content} data-notes={notesActive}>
        {storageError && <p role="alert">浏览器存储受限，关联和刷题统计可能仅在本次打开时有效。</p>}
        {error && <p role="alert">笔记读取失败 · {error} <button onClick={retry}>重试</button></p>}
        {view==='home' && <Dashboard {...summary} notesFailed={!!error} entries={entries} questions={bank?questions:null} disabled={disabled}
          date={date} practice={t=>{assign(t);go('practice')}} record={t=>{props.record(t);go('plan')
            requestAnimationFrame(()=>document.getElementById('day-plan-heading')?.scrollIntoView?.())}}/>}
        <div hidden={view!=='plan'}>{props.plan}</div>
        <div hidden={view!=='records'}>{props.journal}</div>
        <div hidden={view!=='guide'}>{props.guide}</div>
        {view==='nightly' && <><Summary {...summary}/><p className={s.info}>今天更新了 {entries?.filter(n=>china.format(new Date(n.updated))===today).length??'–'} 篇笔记，本机刷题 {stats.count} 道，答对 {stats.correct} 道。</p>{props.nightly}</>}
        <Suspense fallback={<p role="status">正在打开…</p>}>
          {seen.some(v=>notesViews.includes(v)) && <div className={s.notesFrame} hidden={!notesActive}>
            {session?<WorkspaceDialogs><Notes {...session} startHome desk={{target,active:notesActive&&!dialogOpen,go,current:note,
              setEntries,refresh,add:(note,text,index)=>draft({note,text,index}),linked:id=>questions.filter(q=>links[q.id]===id)}}/></WorkspaceDialogs>
              :!error && <p role="status">正在打开笔记…</p>}
          </div>}
          {bank && seen.some(v=>bankViews.includes(v)) && <div hidden={!bankActive}>
            <Bank initial={questions} owner={owner} startPractice={false} update={update}
              desk={{active:bankActive&&!dialogOpen,target,go,task,clearTask:()=>assign(undefined),grade,link,
                current:question,linked:id=>entries?.find(n=>n.id===links[id])}}/>
          </div>}
          {bank && seen.includes('experiments') && <div hidden={view!=='experiments'}>
            <Experiments initial={bank.filter(q=>q.project===experimentProject)} owner={owner} back={()=>go('bank')}/>
          </div>}
          {!bank && (bankActive || view==='experiments') && <p role="alert">题库暂时不可用。<button onClick={()=>location.reload()}>重新加载</button></p>}
          {view==='exams' && <Exams/>}
        </Suspense>
        {view==='settings' && <section className={s.panel}><header><h2>工作台设置</h2></header>
          <label><input type="checkbox" checked={compact} onChange={toggle}/> 桌面端收起侧栏</label>
          <p>题目与笔记的关联、今日刷题统计保存在当前浏览器，按账号区分。学习时长按已保存的学习记录统计。</p>
          <div className={s.actions}><button onClick={()=>{
            go('plan')
            requestAnimationFrame(()=>{
              const settings=document.getElementById('study-settings')
              if(settings instanceof HTMLDetailsElement) {settings.open=true;settings.scrollIntoView({block:'center'})}
            })
          }}>学习计划设置</button><button onClick={()=>clock.current?.show()}>专注时长设置</button></div>
        </section>}
      </main>
    </div>
    <nav className={s.bottom} aria-label="快速导航">{(Object.keys(short) as View[]).map(v=>tab(v,true))}
      <button onClick={()=>pop('menu')}><Ellipsis/>更多</button></nav>
    {popup==='menu' && <Dialog title="知屿" close={()=>pop(null)}>{menu}</Dialog>}
    {popup==='search' && <Dialog title="全局搜索" close={()=>pop(null)}>
      <Finder owner={owner} entries={entries} questions={questions} schedule={schedule} records={records} go={go} date={date}/>
    </Dialog>}
    {popup==='ai' && <Dialog title="AI 助手" drawer close={()=>pop(null)}>
      <Assistant owner={owner} context={context} available={!!session?.aiAvailable} go={go}/>
    </Dialog>}
    {pair && <Dialog title="关联笔记" close={()=>link(undefined)}>
      <LinkNote entries={entries} item={pair} current={links[pair.id]} select={id=>associate(pair.id,id)}/>
    </Dialog>}
    {convert && <NewQuestion source={convert} owner={owner} enabled={!!bank} close={()=>draft(undefined)} saved={row=>{
      update(prev=>[row,...prev]);associate(row.id,convert.note.id);draft(undefined);go('bank',{id:row.id})
    }}/>}
  </div>
}
