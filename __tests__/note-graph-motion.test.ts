import { expect,it } from 'vitest'
import { layout,folderKey } from '@/features/notes/graph-layout'
import { startMotion,stepMotion } from '@/features/notes/graph-motion'

const {nodes,stems}=layout(['A','A','A','B'].map((folder,i)=>({folder,id:String(i),title:String(i),updated:''})))
const edges=[{a:'0',b:'1'}]

it('moves connected notes and folder nodes, settles and leaves other groups alone',()=>{
  const m=startMotion('0',nodes,edges,stems,new Map())
  m.delta={x:100,y:0}
  let state=stepMotion(m,16)
  expect(state.next.get('0')).toEqual({x:100,y:0})
  expect(state.active).toBe(true)
  expect(state.next.get('1')!.x).toBeGreaterThan(0)
  for(let i=0;i<100 && state.active;i++)state=stepMotion(m,16)
  expect(state.active).toBe(false)
  expect(state.next.get('1')!.x).toBe(52)
  expect(state.next.get('2')!.x).toBeLessThan(52)
  expect(state.next.get(folderKey('A'))!.x).toBe(35)
  expect(state.next.has('3')).toBe(false)
})
it('supports reduced motion and dragging from an existing position',()=>{
  const m=startMotion(folderKey('A'),nodes,edges,stems,new Map([['1',{x:10,y:0}]]))
  m.delta={x:50,y:0}
  const state=stepMotion(m,16,true)
  expect(state.active).toBe(false)
  expect(state.next.get('1')!.x).toBeCloseTo(44)
  expect(state.next.get('0')!.x).toBeCloseTo(34)
})
