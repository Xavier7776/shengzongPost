import { useState } from 'react'
import { SlidersHorizontal } from 'lucide-react'
import { request, type useNotebook } from './client'
import { Feedback, useTask } from './learning-ui'
import { day, validSettings, type Today } from './workspace'
import s from './notes.module.css'

export function ReviewPlan({data,book,owner,saved,disabled,extra}:{
  data:Today; book:ReturnType<typeof useNotebook>; owner:number; disabled:boolean; saved:()=>void; extra:()=>void
}) {
  const [edit,toggle] = useState(false)
  const [settings,change] = useState(data.settings)
  const {goal,newLimit,focus,weakFirst} = settings
  const {run,working,error} = useTask()
  const folders = [...new Set([...book.items.map(t=>t.folder),focus].filter(Boolean))]
  const max = Math.max(1,...data.forecast)
  function save() {
    void run(async signal=>{
      await request('/learn',{type:'settings',owner,id:null,settings},signal)
      saved()
    })
  }
  return <section className={s.plan}>
    <div className={s.row}>
      <b>今日进度</b>
      <button aria-expanded={edit} onClick={()=>toggle(!edit)}><SlidersHorizontal/>调整计划</button>
    </div>
    {edit ? <form onSubmit={e=>{e.preventDefault();save()}}>
      <label>每日目标<input required type="number" min={1} max={100} value={goal || ''}
        onChange={e=>{const value = Number(e.target.value);change({...settings,goal:value,newLimit:Math.min(newLimit,value)})}}/>题</label>
      <label>每日新题上限<input required type="number" min={0} max={goal} value={newLimit}
        onChange={e=>change({...settings,newLimit:Number(e.target.value)})}/>题</label>
      <label>重点目录<select value={focus} onChange={e=>change({...settings,focus:e.target.value})}>
        <option value="">全部目录</option>{folders.map(folder=><option key={folder}>{folder}</option>)}
      </select></label>
      <label>薄弱题优先<input type="checkbox" checked={weakFirst} onChange={e=>change({...settings,weakFirst:e.target.checked})}/></label>
      <p className={s.hint}>先复习到期题，再学新题。薄弱题按上一次的「忘了」和「模糊」判断。每天北京时间零点更新。</p>
      <Feedback error={error}/>
      <button className={s.primary} disabled={disabled || working || !validSettings(settings)}>保存计划</button>
    </form> : <>
      <div className={s.tally}><b>{data.completed}</b> / {data.settings.goal} 题 <small>待练 {data.due} 题</small></div>
      <progress aria-label="今日完成题数" value={Math.min(data.completed,data.settings.goal)} max={data.settings.goal}/>
      <p className={s.hint}>新题 {data.introduced} / {data.settings.newLimit}{data.settings.weakFirst && ' · 薄弱优先'}
        {data.settings.focus && ' · 重点 '+data.settings.focus}</p>
      <details>
        <summary>未来 7 天安排</summary>
        <div className={s.week}>{data.forecast.map((n,i)=><div key={i}>
          {n}<div style={{height:Math.max(2,46*n/max)}}/>
          {i===0?'今':'日一二三四五六'[new Date(data.reset+(i-1)*day+8*3600000).getUTCDay()]}
        </div>)}</div>
        <p className={s.hint}>按现有题目估算待练量，评分后会重新排期。每天同一题只计一次。</p>
      </details>
      {!!data.missed && <button className={s.extra} disabled={disabled} onClick={extra}>还有 {data.missed} 题未排入今日计划，查看全部</button>}
    </>}
  </section>
}
