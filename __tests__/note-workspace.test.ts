import { expect,it } from 'vitest'
import { layout, neighbours } from '@/features/notes/graph-layout'
import { day,dayStart,defaults,schedule,type PlanCard } from '@/features/notes/workspace'

const now=Date.parse('2026-12-22T09:00:00+08:00')
const make=(key:string,patch:Partial<PlanCard>={}):PlanCard=>({
  key,question:key,answer:'1',title:'测试',folder:'A',id:'note',weak:false,attempts:0,minutes:0,due:0,...patch,
})
it('resets once at Shanghai midnight and budgets fresh cards after due and difficult cards',()=>{
  expect(dayStart(now)).toBe(Date.parse('2026-12-22T00:00:00+08:00'))
  expect(dayStart(dayStart(now)-1)).toBe(dayStart(now)-day)
  const cards=[make('one'),make('two',{folder:'B'}),make('three',{due:now-5,attempts:1}),
    make('four',{weak:true,due:now-2,attempts:2}),make('five',{attempts:1,due:now+day})]
  const result=schedule(cards,{...defaults,focus:'B',goal:3,newLimit:1},new Set(),0,now,false)
  expect(result.cards.map(c=>c.key)).toEqual(['four','three','two'])
  expect(result.missed).toBe(1)
  expect(result.forecast).toEqual([3,2,0,0,0,0,0])
  expect(result.next).toBe(now+day)
})
it('allows due retries after reaching the target and offers optional extra practice',()=>{
  const cards=[make('one'),make('two',{weak:true,due:now-1,attempts:1})]
  const settings={...defaults,goal:1,newLimit:0}
  const seen=new Set(['notetwo'])
  expect(schedule(cards,settings,seen,0,now,false).cards.map(c=>c.key)).toEqual(['two'])
  expect(schedule(cards,settings,seen,0,now,true).due).toBe(2)
})
it('reserves a later same-day retry even when new capacity is exhausted',()=>{
  const later = make('retry',{attempts:1,due:now+600000,minutes:10})
  const data = schedule([later,make('new')],{...defaults,goal:1,newLimit:1},new Set(['noteretry']),1,now,false)
  expect(data.due).toBe(0)
  expect(data.next).toBe(later.due)
  expect(data.forecast).toEqual([1,1,0,0,0,0,0])
})
it('lays out isolated notes, folders and neighbours with stable coordinates on both widths',()=>{
  const entries=Array.from({length:46},(_,i)=>({id:String(i),title:'笔记'+i,folder:i<2?'A':i<14?'B':'',updated:''}))
  for (const small of [false,true]) {
    const map=layout(entries,small)
    expect(map.nodes.size).toBe(49)
    expect(map.stems.length).toBe(entries.length)
    expect(new Set(Array.from(map.nodes.values(),n=>[n.x,n.y].join())).size).toBe(map.nodes.size)
    expect(layout(entries,small)).toEqual(map)
  }
  expect(neighbours([{a:'1',b:'2'},{a:'3',b:'1'}],'1')).toEqual(['2','3'])
  expect(layout([]).nodes.size).toBe(0)
})
