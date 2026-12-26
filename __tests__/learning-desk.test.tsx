import { cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import LearningDesk from '@/features/desk/LearningDesk'
import { parseView, practiceKey, practiceStats, related } from '@/features/desk/model'
import { defaultPlan } from '@/features/study-plan/model'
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

it('rejects a changed note owner, isolates experiments and preserves the mounted plan across views',async()=>{
  vi.stubGlobal('fetch',vi.fn().mockResolvedValue(Response.json({owner:3,entries:[{id:'x',title:'其他账号'}]})))
  vi.stubGlobal('scrollTo',vi.fn())
  render(<LearningDesk owner={2} bank={[item,{...item,q:'实验记录',id:'q2',project:experimentProject}]} today={today}
    records={[]} snapshot={defaultPlan(today)} disabled={false}
    plan={<input aria-label="待保存的计划"/>} guide={null} journal={<p>记录视图</p>} nightly={null}
    chooseDate={vi.fn()} record={vi.fn()}/>)
  expect(await screen.findByRole('alert')).toHaveTextContent('登录账号已变化')
  expect(screen.queryByText('其他账号')).toBeNull()
  expect(screen.queryByText('实验记录')).toBeNull()
  expect(screen.getByText(item.q)).toBeInTheDocument()
  const nav=within(screen.getByRole('navigation',{name:'学习导航'}))
  fireEvent.click(nav.getByRole('button',{name:'学习计划'}))
  fireEvent.change(screen.getByLabelText('待保存的计划'),{target:{value:'章节草稿'}})
  fireEvent.click(nav.getByRole('button',{name:'学习记录'}))
  expect(location.search).toBe('?view=records')
  expect(screen.getByText('记录视图')).toBeVisible()
  fireEvent.click(nav.getByRole('button',{name:'学习计划'}))
  expect(screen.getByLabelText('待保存的计划')).toHaveValue('章节草稿')
})
