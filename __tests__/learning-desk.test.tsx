import { cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { pendingBatch } from '@/features/desk/useStudySync'
import { validBatch } from '@/features/desk/sync-model'
import { daysOfHistory } from '@/features/desk/History'
import LearningDesk from '@/features/desk/LearningDesk'
import { parseView, practiceKey, practiceStats, related } from '@/features/desk/model'
import { experimentProject, type Question } from '@/features/questions/model'

const today='2026-11-23'
const item:Question={id:'q1',q:'如何实现迭代？',a:'循环',c:'Java',project:'开发',
  revision:1,mistakes:2,fav:false,archived:false,qCount:0,aCount:0}

afterEach(()=>{
  cleanup()
  localStorage.clear()
  history.replaceState(null,'','/')
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

it('limits practice recommendations to active related questions and scopes counts by owner and date',()=>{
  expect(related([item,{...item,archived:true},{...item,c:'设计'}],
    {title:'Java 后端',id:'backend',track:'backend',minutes:45,review:false})).toEqual([item])
  const key=practiceKey(2,today)
  localStorage.setItem(key,'{"count":4,"correct":3}')
  expect(practiceStats(key)).toEqual({count:4,correct:3})
  expect(practiceStats(practiceKey(3,today)).count).toBe(0)
  expect(practiceStats(practiceKey(2,'2026-11-24')).count).toBe(0)
  localStorage.setItem(key,'{"count":3,"correct":4}')
  expect(practiceStats(key)).toEqual({count:0,correct:0})
  expect(parseView('constructor')).toBe('home')
  expect(parseView('mistakes')).toBe('mistakes')
})

it('only exposes three tabs and keeps unfinished work when switching',async()=>{
  vi.stubGlobal('fetch',vi.fn(async (url:string)=>Response.json(url.endsWith('desk-sync') ?
    {day:today,count:4,correct:3,links:{}} : {owner:3,entries:[{id:'x',title:'其他账号'}]})))
  render(<LearningDesk owner={2} bank={[item,{...item,q:'实验记录',id:'q2',project:experimentProject}]} today={today}
    tasks={()=><input aria-label="待保存的计划"/>}/>)
  expect(screen.getByRole('button',{name:'历史记录'})).toBeVisible()
  const nav=within(screen.getByRole('navigation',{name:'学习导航'}))
  expect(nav.getAllByRole('button').map(b=>b.textContent)).toEqual(['今日任务','笔记','刷题'])
  fireEvent.change(screen.getByLabelText('待保存的计划'),{target:{value:'章节草稿'}})
  const notes=nav.getByRole('button',{name:'笔记'})
  fireEvent.pointerEnter(notes)
  fireEvent.focus(notes)
  expect(nav.getByRole('button',{name:'今日任务'})).toHaveAttribute('aria-current','page')
  expect(fetch).not.toHaveBeenCalledWith('/api/admin/notes/session',expect.anything())
  fireEvent.click(notes)
  expect(await screen.findByRole('alert')).toHaveTextContent('登录账号已变化')
  expect(fetch).toHaveBeenCalledWith('/api/admin/notes/session',expect.anything())
  expect(screen.queryByText('其他账号')).toBeNull()
  expect(location.search).toBe('?view=notes')
  fireEvent.click(nav.getByRole('button',{name:'今日任务'}))
  expect(screen.getByLabelText('待保存的计划')).toHaveValue('章节草稿')
})

it('keeps local history until acknowledged and reuses import keys for retries',()=>{
  const id='10000000-0000-4000-8000-000000000001'
  localStorage.setItem(practiceKey(2,today),'{"count":4,"correct":2}')
  localStorage.setItem(practiceKey(3,today),'{"count":9,"correct":8}')
  localStorage.setItem('zhiyu.links.v1.2',JSON.stringify({[id]:id,bad:'id'}))
  const {batch,acknowledge}=pendingBatch(2,new Map())
  expect(validBatch(batch)).toBe(true)
  expect(batch.grades).toMatchObject([{day:today,count:4,correct:2}])
  expect(batch.links).toEqual({[id]:id})
  expect(pendingBatch(2,new Map()).batch).toEqual(batch)
  expect(validBatch({...batch,grades:[{id,day:today,count:1,correct:2}]})).toBe(false)
  acknowledge()
  expect(pendingBatch(2,new Map()).batch).toEqual({grades:[],links:{}})
  expect(practiceStats(practiceKey(3,today)).count).toBe(9)
})

it('groups past activity by China date and keeps archived questions distinct from practice counts',()=>{
  const note={id:'x',title:'旧笔记',folder:'',updated:'2026-11-22T17:02:00.000Z'}
  const archived={...item,archived:true,createdDay:'2026-11-21'}
  const stats={day:'2026-11-22',count:12,correct:8,detailed:0}
  const days=daysOfHistory([],[note],[archived],{reviews:[],practice:[stats]})
  expect(days.map(([date])=>date)).toEqual([today,stats.day,archived.createdDay])
  expect(days[0][1].notes).toEqual([note])
  expect(days[1][1]).toMatchObject({stats,questions:[]})
  expect(days[2][1].questions).toEqual([archived])
})

it('bounds offline uploads by bytes, validates timestamps and keeps every attempt until acknowledged',()=>{
  const grade={id:'30000000-0000-4000-8000-000000000001',day:today,count:1,correct:0,
    question:'20000000-0000-4000-8000-000000000001',title:'题'.repeat(240),answeredAt:Date.parse(today+'T08:00:00Z')}
  for(const invalid of [{question:'invalid'},{title:''},{answeredAt:0},{day:'2026-11-24'},{count:2}]){
    expect(validBatch({grades:[{...grade,...invalid}],links:{}})).toBe(false)
  }
  for(let i=0;i<150;i++){
    const id=crypto.randomUUID()
    localStorage.setItem('zhiyu.pending.2.'+id,JSON.stringify({...grade,id}))
  }
  let sent=0
  while(sent<150){
    const {batch,acknowledge,more}=pendingBatch(2,new Map())
    expect(validBatch(batch)).toBe(true)
    expect(batch.grades.length).toBeGreaterThan(0)
    expect(new TextEncoder().encode(JSON.stringify({owner:2,type:'sync',...batch})).length).toBeLessThan(64000)
    sent+=batch.grades.length
    expect(more).toBe(sent<150)
    acknowledge()
  }
  expect(sent).toBe(150)
  expect(localStorage.length).toBe(0)
})
