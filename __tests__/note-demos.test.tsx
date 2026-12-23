import { fireEvent, render, screen } from '@testing-library/react'
import { expect, it } from 'vitest'
import { demos, segments } from '@/features/notes/demos/catalog'
import { Experiment } from '@/features/notes/demos/Experiment'
import type { Demo } from '@/features/notes/demos/model'

const paragraph=(text:string)=>({type:'paragraph',content:[{type:'text',text}]})

it('recognizes both archive layouts without dropping surrounding content or incomplete cards',()=>{
  const quote={type:'blockquote',content:[paragraph('演示 · 原始参数快照'),paragraph('相邻损失差相关系数 φ 0.80')]}
  const old=[paragraph('交互演示：改变收缩系数，观察归档MAE'),paragraph('0.375'),paragraph('允许探索0至1的损失曲线')]
  const nodes=[paragraph('开头'),...old,quote,old[0],paragraph('未完成')]
  const parts=segments(nodes)
  expect(parts.flatMap(p=>p.nodes)).toEqual(nodes)
  expect(parts.map(p=>p.demo)).toEqual([undefined,demos.shrink,demos.serial,undefined])
})

it('updates the distribution, distances and CRPS, restores defaults and retains the source',()=>{
  const {container}=render(<Experiment demo={demos.cdf}>归档内容</Experiment>)
  const line=()=>container.querySelector('polyline')?.getAttribute('points')
  const initial=line()
  expect(screen.getByText('6.25')).toBeVisible()
  fireEvent.change(screen.getByLabelText('真实观测（MW）'),{target:{value:'131'}})
  expect(screen.getByText('22.25')).toBeVisible()
  fireEvent.change(screen.getByLabelText('预测分布尺度倍率'),{target:{value:'0.45'}})
  expect(line()).not.toEqual(initial)
  expect(screen.getByText('27.06')).toBeVisible()
  fireEvent.click(screen.getByText('重置'))
  expect(line()).toBe(initial)
  expect(screen.getByText('6.25')).toBeVisible()
  fireEvent.click(screen.getByText('查看原始快照'))
  expect(screen.getByText('归档内容')).toBeVisible()
})

it('only reveals observed steps and retains the first breach',()=>{
  render(<Experiment demo={demos.reveal}>原图</Experiment>)
  const slider=screen.getByRole('slider')
  expect(screen.getAllByText('?')).toHaveLength(3)
  fireEvent.change(slider,{target:{value:'2'}})
  expect(screen.getByText('尚未确定')).toBeVisible()
  fireEvent.change(slider,{target:{value:'6'}})
  expect(screen.getByText('已确定失败')).toBeVisible()
  expect(demos.reveal.calculate(6).path).toEqual([.4,.8,1.4,.7,1.8,.6])
})

it('reproduces reference values and responds to switching modes',()=>{
  expect(demos.cosine.calculate(3).stats.能量保留比例).toBe('92.68%')
  expect(demos.tradeoff.calculate(.3,.75).stats.相对不收缩的风险差).toBe('-2.375')
  expect(demos.bootstrap.calculate(0,2,4,6).stats.样本均值).toBe('-0.750')
  expect(demos.covariance.calculate(0).stats.条件数).toBe('∞')
  expect(demos.covariance.calculate(.25).stats.条件数).toBe('10.00')
  render(<Experiment demo={demos.scaling}>原图</Experiment>)
  expect(screen.getByText('联合越界')).toBeVisible()
  fireEvent.click(screen.getByText('仅改变测试'))
  expect(screen.getByText('联合覆盖')).toBeVisible()
})

it.each(Object.entries(demos))('keeps %s finite at defaults and control endpoints',(_,demo:Demo)=>{
  const defaults=demo.controls.map(c=>c.initial)
  for(const [i,c] of demo.controls.entries()) {
    for(const value of c.choices?c.choices.map((_,j)=>j):[c.min,c.initial,c.max]) {
      const input=defaults.slice()
      input[i]=value
      const result=demo.calculate(...input)
      expect(JSON.stringify(result)).not.toMatch(/NaN|Infinity|null/)
      expect(result.plot||result.bars||result.matrices||result.path).toBeTruthy()
    }
  }
})
