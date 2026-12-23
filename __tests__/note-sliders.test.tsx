import { fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { expect, it, vi } from 'vitest'
import NoteReader from '@/features/notes/NoteReader'
import { blank } from '@/features/notes/model'
import { segments } from '@/features/notes/demos/catalog'
import { sliderDemo } from '@/features/notes/demos/slider'

const line=(text:string,level=0)=>({
  type:level?'heading':'paragraph',attrs:level?{level}:undefined,content:[{type:'text',text}],
})
const quote=(text:string)=>({type:'blockquote',content:text.split('\n').map(t=>line(t))})
const example=`滑杆图｜权重如何影响组合预测的绝对误差
参数｜模型 B 权重｜0.5
指标｜模型 A 误差（MW）｜组合误差（MW）
0｜4｜4
0.25｜4｜2.5
0.5｜4｜1
0.75｜4｜0.5
1｜4｜2`
const negative=`滑杆图｜偏差与修正量
参数｜修正量｜0.75
指标｜偏差（MW）
0.25｜-2
0.75｜-1
1.25｜-0.5`

it('renders new topics inside separate answers with a moving plot cursor, scaled bars and reset',async()=>{
  const questions=[1,2,3].map(n=>line('问题0'+n+' · 第'+(n+2)+'章 · 考点'+n,3))
  const charts=[example,negative,example.replace('权重如何影响组合预测的绝对误差','验证预测结果')]
  const body={type:'doc',content:[
    line('一、今日模拟答辩题目',2),...questions.flatMap((q,i)=>[q,line('题干'+i)]),
    line('二、详细参考答案',2),...questions.flatMap((q,i)=>[q,line('口述'+i),quote(charts[i]),line('结论'+i)]),
    line('三、本期核心公式与重点记忆',2),line('复习'),
  ]}
  const {container}=render(<NoteReader note={{...blank(),body}} preview={vi.fn()} review={vi.fn()}/>)
  expect(screen.queryByRole('slider')).toBeNull()
  expect(screen.getByText('直达交互演示 · 共 3 处')).toBeInTheDocument()
  for(const summary of container.querySelectorAll('summary'))fireEvent.click(summary)
  await waitFor(()=>expect(screen.getAllByRole('slider')).toHaveLength(3))
  const sliders=screen.getAllByRole('slider')
  const first=within(container.querySelectorAll<HTMLElement>('[data-demo]')[0])
  const cursor=()=>first.getByRole('img').querySelector('svg')?.parentElement?.querySelector('div[style*="left"]')
  expect(cursor()).toHaveStyle({left:'50%'})
  fireEvent.change(sliders[0],{target:{value:'0.75'}})
  expect(first.getByText('0.5',{selector:'dd'})).toBeVisible()
  expect(cursor()).toHaveStyle({left:'75%'})
  expect(sliders[2]).toHaveValue('0.5')
  fireEvent.click(first.getByText('重置'))
  expect(sliders[0]).toHaveValue('0.5')
  expect(cursor()).toHaveStyle({left:'50%'})
  fireEvent.click(first.getByText('查看原始快照'))
  expect(first.getByText('0.75｜4｜0.5')).toBeVisible()
  const second=container.querySelectorAll('[data-demo]')[1]
  expect(second.querySelector('output')).toHaveTextContent('0.75')
  expect(second.querySelector('span[style*="width"]')).toHaveStyle({width:'50%'})
  fireEvent.change(sliders[1],{target:{value:'1.25'}})
  expect(second.querySelector('output')).toHaveTextContent('1.25')
  expect(second.querySelector('span[style*="width"]')).toHaveStyle({width:'25%'})
})

it('matches the stated model error for every setting, including both endpoints',()=>{
  const demo=sliderDemo(quote(example))!
  for(const x of [0,.25,.5,.75,1]){
    const result=demo.calculate(x)
    expect(result.stats['组合误差（MW）']).toBe(Math.abs(4-6*x))
    expect(result.plot?.cursor).toBe(x)
  }
})

it.each([
  example.replace('0.25','0.1'), example.replace('0.25','0'), example.replace('0.5\n指标','0.6\n指标'),
  example.replace('2.5','Infinity'), example.replace('2.5','1+2'), example.replace('2.5',''),
  example.replace('组合误差','模型 A 误差'), negative.replace('-2','-1').replace('-0.5','-1'),
  negative.replace('1.25｜-0.5','1.25｜-0.5｜1'), negative.replace('滑杆图｜','滑杆图|'),
])('leaves malformed or unchanging slider data as normal text, case %#',source=>{
  const nodes=[line('前'),quote(source),line('后')]
  expect(segments(nodes)).toEqual([{nodes}])
})
