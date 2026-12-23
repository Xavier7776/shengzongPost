import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { expect, it, vi } from 'vitest'
import NoteReader from '@/features/notes/NoteReader'
import { blank } from '@/features/notes/model'
import { readingBlocks, readingSections } from '@/features/notes/reading'

const pic='018a2ebb-0000-4000-8000-1234567890ab'
const line=(text:string,level=0)=>({
  type:level?'heading':'paragraph',attrs:level?{level}:undefined,content:[{type:'text',text}],
})
const questions=[1,2,3].map(n=>line('问题0'+n+' · 第'+(n+2)+'章',3))
const note={...blank(),id:'abc',title:'学习记录',images:[pic],body:{type:'doc',content:[
  line('一、今日模拟答辩题目',2),...questions.flatMap((q,i)=>[q,line('题干'+i)]),
  line('二、详细参考答案',2),questions[0],line('**第 01 期 · 12 月 7 日 · 方法** · 第三章'),
  line('口述',3),line('![示意图](attachment:'+pic+')'),line('另一种问法与解法',2),
  line('|样本|均值|'),line('|---|---|'),line('|甲|3|'),
  questions[1],line('第二份答案'),questions[2],line('第三份答案'),line('当日复习',2),line('重点提示'),
]}}

it('shows prompts first, preserves alternate headings and opens answers independently',async()=>{
  const preview=vi.fn()
  const {container}=render(<NoteReader note={note} preview={preview} review={vi.fn}/>)
  const toggles=container.querySelectorAll('summary')
  expect(toggles).toHaveLength(3)
  expect(screen.getByText('题干2')).toBeVisible()
  expect(screen.getByText('重点提示')).toBeVisible()
  expect(screen.queryByRole('img')).toBeNull()
  fireEvent.click(toggles[0])
  expect(await screen.findByRole('table')).toBeVisible()
  expect(screen.getByText('另一种问法与解法')).toBeVisible()
  const image=screen.getByRole('img')
  expect(image).toHaveAttribute('src','/api/admin/notes?id=abc&imageId='+pic)
  fireEvent.click(image)
  expect(preview).toHaveBeenCalledWith(pic)
  fireEvent.click(toggles[1])
  expect(await screen.findByText('第二份答案')).toBeVisible()
  expect(image).toBeVisible()
  fireEvent.click(toggles[0])
  await waitFor(()=>expect(screen.queryByRole('img')).toBeNull())
  expect(screen.getByText('第二份答案')).toBeVisible()
})

it('falls back to all blocks for an incomplete issue, without fetching unowned or remote media',()=>{
  const body={type:'doc',content:[...note.body.content.filter(n=>n!==questions[1]),line('![external](https://example.org/image.png)')]}
  expect(readingSections(body)).toBeNull()
  render(<NoteReader note={{...note,images:[],body}} preview={vi.fn()} review={vi.fn()}/>)
  expect(screen.getByText('第二份答案')).toBeVisible()
  expect(screen.getByText('原图已移除')).toBeVisible()
  expect(screen.queryByRole('img')).toBeNull()
})

it('renders editable steps and signed bars and leaves invalid sources untouched',()=>{
  const quote=(...text:string[])=>({type:'blockquote',content:text.map(t=>line(t))})
  const body={type:'doc',content:[
    quote('流程图｜验证方案','冻结｜固定参数','回放｜比较误差'),
    quote('对比图｜误差（MW）','甲｜-2','乙｜6'),
    quote('对比图｜有误','甲｜0','乙｜Infinity'),
  ]}
  const {container}=render(<NoteReader note={{...note,images:[],body}} preview={vi.fn()} review={vi.fn()}/>)
  expect(container.querySelectorAll('figure')).toHaveLength(2)
  expect(screen.getAllByRole('listitem')).toHaveLength(2)
  expect(container.querySelector('[data-negative=true]')).toHaveStyle({left:'0%',width:'25%'})
  expect(container.querySelector('[data-negative=false]')).toHaveStyle({left:'25%',width:'75%'})
  expect(screen.getByText('乙｜Infinity').closest('blockquote')).toBeVisible()
})

it('keeps display equations intact and ends an imported table before the next paragraph',()=>{
  const table='|组别|数值|\n|---|---|\n|甲|12|'
  const nodes=[line('\\[a'),line('=b\\]'),line(table),line('读图结论')]
  expect(readingBlocks(nodes)).toEqual([{text:'\\[a =b\\]'},{text:table},{text:'读图结论'}])
})
