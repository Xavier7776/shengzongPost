import { useMemo, useState } from 'react'
import { ArrowRight, Bookmark, CalendarDays, Check, ChevronRight, Clock3, FileText, PencilLine, Play, SquareX, Target } from 'lucide-react'
import FocusTimer from '@/shared/ui/FocusTimer'
import type { SavedEntry } from '../study-records/model'
import { addDays, startOfWeek, focusLabels } from '../study-plan/model'
import type { PlannedDay, PlannedTask } from '../study-plan/planner'
import { shortDate, weekdayLabel } from '../study-plan/PlanCalendar'
import type { Entry } from '../notes/model'
import type { Overview } from '../notes/insights'
import type { Question } from '../questions/model'
import type { Go } from './model'
import s from './desk.module.css'

type Props = {
  today:string; day:PlannedDay; records?:SavedEntry[] | null; entries?:Entry[]; overview?:Overview
  questions:Question[] | null; stats:{count:number;correct:number}; disabled:boolean; notesFailed?:boolean
  go:Go; record:(task:PlannedTask)=>void; practice:(task:PlannedTask)=>void; date:(day:string)=>void
}
const stamp=new Intl.DateTimeFormat('zh-CN',{month:'numeric',day:'numeric',hour:'2-digit',minute:'2-digit',timeZone:'Asia/Shanghai'})
const duration=(n:number)=> n>=60 ? Math.floor(n/60)+' 小时'+(n%60?' '+n%60+' 分钟':'') : n+' 分钟'

export function Summary({today,day,stats,go,overview,records}:Pick<Props,'today'|'day'|'stats'|'go'|'overview'|'records'>) {
  const done=day.completed.length
  const total=done+day.tasks.length
  const percent=total ? Math.round(100*done/total) : 0
  return <div className={s.stats} aria-label={today+' 学习概览'}>
    <button onClick={()=>go('records')}><Clock3/><span>今日学习<strong>{records?duration(day.spent):'–'}</strong><small>已记录 {records?done:'–'} 项</small></span></button>
    <button onClick={()=>go('practice')}><PencilLine/><span>今日刷题<strong>{stats.count} 道</strong><small>本机答对 {stats.correct} 道</small></span></button>
    <button onClick={()=>go('notes',{action:'review'})}><Bookmark/><span>待复习<strong>{overview?.due ?? '–'} 题</strong><small>笔记自测已练 {overview?.completed ?? '–'} 题</small></span></button>
    <button onClick={()=>go('plan')}><Target/><span>今日计划进度<strong>{day.paused?'已暂停':total ? percent+'%' : '暂无任务'}</strong>
      <progress aria-label="今日计划进度" value={percent} max="100"/></span></button>
  </div>
}

function ActivityMap({today,records,date}:Pick<Props,'today'|'records'|'date'>) {
  const [weeks,setWeeks]=useState(52)
  const totals=useMemo(()=>{
    const map=new Map<string,number>()
    for(const item of records??[])map.set(item.date,(map.get(item.date)??0)+item.minutes)
    return map
  },[records])
  const start=addDays(startOfWeek(today),-7*(weeks-1))
  return <section className={s.panel}>
    <header><h2>学习活动热力图</h2>
      <select aria-label="热力图时间范围" value={weeks} onChange={e=>setWeeks(Number(e.target.value))}>
        <option value={52}>近一年</option><option value={26}>近半年</option><option value={13}>近三个月</option>
      </select>
    </header>
    <div className={s.mapScroll}><div className={s.map} style={{gridTemplateColumns:'24px repeat('+weeks+', minmax(0,1fr))',minWidth:weeks*14+24}}>
      <span/>{['一','','三','','五','','日'].map((label,i)=><span key={i}>{label}</span>)}
      {Array.from({length:weeks},(_,i)=>{
        const week=addDays(start,7*i)
        return <div className={s.week} key={week}>
          <span>{Number(week.slice(-2))<=7 && i!==weeks-1?Number(week.slice(5,7))+'月':''}</span>
          {Array.from({length:7},(_,j)=>{
            const d=addDays(week,j), n=totals.get(d)??0
            const title=d+' · '+duration(n)
            return <button key={d} title={title} aria-label={title} disabled={d>today || !records} onClick={()=>date(d)}
              data-level={n>=120?4:n>=60?3:n>=30?2:n?1:0}/>
          })}
        </div>
      })}
    </div></div>
    <footer className={s.legend}>按学习记录时长统计<span/>少{[0,1,2,3,4].map(n=><i data-level={n} key={n}/>)}多</footer>
  </section>
}

export default function Dashboard(props:Props) {
  const {today,day,questions,entries,disabled,go,record,practice}=props
  const wrong=questions?.filter(q=>!q.archived && q.mistakes).sort((a,b)=>b.mistakes-a.mistakes).slice(0,3)
  return <div className={s.dashboard}>
    <div className={s.greeting}>
      <div><small><CalendarDays/>{today.slice(0,4)}年{shortDate(today)} · {weekdayLabel(today)}</small>
        <h2>{day.paused?'今天的计划已暂停':day.tasks.length?'今天还有 '+day.tasks.length+' 项学习任务':day.completed.length?'今天的任务已完成':'今天学点什么？'}</h2>
      </div>
      <div className={s.actions}><button onClick={()=>go('notes',{action:'create'})}><PencilLine/>新建笔记</button>
        <button className={s.blue} onClick={()=>go('practice')}><Play/>开始刷题</button></div>
    </div>
    <Summary {...props}/>
    <div className={s.tiles}>
      <section className={s.panel}>
        <header><h2>今日任务</h2><button onClick={()=>props.date(today)}>查看计划<ChevronRight/></button></header>
        <div className={s.tasks}>
          {day.tasks.map(task=><div key={task.id} className={s.task}>
            <div><button title={'练习 · '+task.title} aria-label={'练习 · '+task.title} onClick={()=>practice(task)}>{task.title} <ArrowRight/></button>
              <small><em>{focusLabels[task.track]}</em><Clock3/>{task.minutes} 分钟</small></div>
            <button disabled={disabled} onClick={()=>record(task)}>记录时长<ChevronRight/></button>
          </div>)}
          {day.completed.map(r=><div key={r.id} className={s.done}><Check/>{r.title}<small>{r.minutes} 分钟</small></div>)}
          {!day.tasks.length && !day.completed.length && <p>{day.paused?'任务已顺延。':'今日暂无待学任务。'}<button onClick={()=>go('records')}>查看学习记录<ArrowRight/></button></p>}
        </div>
      </section>
      <FocusTimer/>
      <section className={s.panel}>
        <header><h2>最近笔记</h2><button onClick={()=>go('notes',{action:'library'})}>全部笔记<ChevronRight/></button></header>
        {entries?.slice(0,3).map(n=><button className={s.row} key={n.id} onClick={()=>go('notes',{id:n.id})}>
          <FileText/><span>{n.title||'未命名笔记'}<small>{n.folder||'未分类'} · {stamp.format(new Date(n.updated))}</small></span><ChevronRight/></button>)}
        {!entries?.length && <p>{entries?'还没有笔记。':props.notesFailed?'暂时无法显示笔记。':'正在读取笔记…'}<button onClick={()=>go('notes',{action:'create'})}>写笔记<ArrowRight/></button></p>}
      </section>
      <section className={s.panel}>
        <header><h2>错题回顾</h2><button onClick={()=>go('mistakes')}>错题本<ChevronRight/></button></header>
        {wrong?.map(q=><button className={s.row} key={q.id} onClick={()=>go('mistakes',{id:q.id})}>
          <SquareX data-mark="wrong"/><span>{q.q||'图片题'}<small>{q.project||q.c} · 答错 {q.mistakes} 次</small></span><ChevronRight/></button>)}
        {!wrong?.length && <p>{wrong?'暂无待巩固的错题。':'题库暂时不可用。'}<button onClick={()=>go('bank')}>查看题库<ArrowRight/></button></p>}
      </section>
    </div>
    <ActivityMap {...props}/>
    <div className={s.tiles}>
      <section className={s.panel}>
        <header><h2>本周安排</h2><button onClick={()=>go('plan')}>学习计划<ChevronRight/></button></header>
        <div className={s.calendar}>{Array.from({length:7},(_,i)=>{
          const date=addDays(startOfWeek(today),i)
          return <button key={date} aria-current={date===today?'date':undefined} onClick={()=>props.date(date)}>
            {weekdayLabel(date)}<strong>{Number(date.slice(-2))}</strong></button>
        })}</div>
      </section>
      <section className={s.panel}>
        <header><h2>推荐复习</h2><button onClick={()=>go('path')}>学习路径<ChevronRight/></button></header>
        {props.overview?.path.filter(n=>!n.done).slice(0,2).map(n=><button className={s.row} key={n.id}
          onClick={()=>go('notes',{id:n.id})}><Bookmark/><span>{n.title}<small>{n.task}</small></span><ChevronRight/></button>)}
        {!props.overview?.path.some(n=>!n.done) && <p>暂无待完成的学习路径。</p>}
      </section>
    </div>
  </div>
}
