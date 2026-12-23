import { useState, type ReactNode } from 'react'
import { Dices, RotateCcw, SlidersHorizontal } from 'lucide-react'
import type { Demo, Result } from './model'
import s from './demo.module.css'

const colors=['#197459','#c26223','#4b74b5']
const tick=(x:number)=>String(Number(x.toPrecision(4)))

function Plot({x,y,lines,cursor,bounds}:NonNullable<Result['plot']>) {
  const points=lines.flatMap(line=>line.points)
  const xs=points.map(p=>p[0]),ys=points.map(p=>p[1])
  const left=Math.min(...xs),right=Math.max(...xs)
  const low=bounds?.[0]??Math.min(...ys),high=bounds?.[1]??Math.max(...ys)
  const px=(v:number)=>100*(v-left)/(right-left||1)
  const py=(v:number)=>high===low?50:100*(high-v)/(high-low)
  const grid=[0,.25,.5,.75,1]
  return <div className={s.plot} role="img" aria-label={x+'与'+y+'，'+lines.map(l=>l.label).join('、')}>
    <div className={s.legend}>{lines.map((line,i)=><span key={line.label}>
      <i style={{background:colors[i]}}/>{line.label}</span>)}</div>
    <div className={s.axis}>{y}</div>
    <div className={s.frame}>
      {grid.map(f=><div className={s.grid} key={f} style={{bottom:f*100+'%'}}>
        <span>{tick(low+f*(high-low))}</span></div>)}
      <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
        {lines.map((line,i)=>!line.dots&&<polyline key={line.label} fill="none" stroke={colors[i]}
          strokeWidth="2.5" strokeLinejoin="round" vectorEffect="non-scaling-stroke"
          strokeDasharray={i===1?'6 4':undefined}
          points={line.points.map(([a,b])=>px(a)+','+py(b)).join(' ')}/>)}
      </svg>
      {lines.map((line,i)=>line.points.length<=20&&line.points.map(([a,b],j)=>
        <i className={s.dot} key={i+'-'+j} style={{background:colors[i],left:px(a)+'%',top:py(b)+'%'}}/>))}
      {cursor!==undefined && <div className={s.cursor} style={{left:px(cursor)+'%'}}>
        {lines.map(({points,dots},i)=>{
          if(dots)return null
          const j=points.findIndex(([a])=>a>=cursor)
          if(j<0)return null
          const [a,b]=points[j], [prev,height]=points[Math.max(0,j-1)]
          const value=a===prev?b:height+(b-height)*(cursor-prev)/(a-prev)
          return <i key={i} className={s.dot} style={{background:colors[i],top:py(value)+'%'}}/>
        })}
      </div>}
      {[0,.5,1].map(f=><span className={s.tick} key={f} style={{left:f*100+'%'}}>{tick(left+f*(right-left))}</span>)}
    </div>
    <div className={s.x}>{x}</div>
  </div>
}

function Bars({bars,floor=0,ceiling=0}:{bars:NonNullable<Result['bars']>;floor?:number;ceiling?:number}) {
  const values=Object.values(bars)
  const min=Math.min(0,floor,...values),span=Math.max(ceiling,...values,0)-min||1
  return <div className={s.bars}>{Object.entries(bars).map(([label,value])=>
    <div key={label}>{label}<strong>{Number(value.toFixed(4))}</strong>
      <div><i style={{left:-min/span*100+'%'}}/><span style={{
        background:value<0?'#bf6624':undefined,left:(Math.min(0,value)-min)/span*100+'%',width:Math.abs(value)/span*100+'%',
      }}/></div>
    </div>)}</div>
}

export function Experiment({demo,children}:{demo:Demo;children:ReactNode}) {
  const initial=()=>demo.controls.map(c=>c.initial)
  const [values,set]=useState(initial)
  const [source,show]=useState(false)
  const result=demo.calculate(...values)
  const change=(index:number,value:number)=>set(v=>v.map((n,i)=>index===i?value:n))
  return <section className={s.demo} aria-label={demo.title} data-demo="" tabIndex={-1}>
    <div className={s.top}><span><SlidersHorizontal/>交互演示</span>
      <button type="button" onClick={()=>set(initial())}><RotateCcw/>重置</button></div>
    <h4>{demo.title}</h4>
    <div className={s.controls}>
      {demo.controls.map(({label,min,max,step,choices,visible},i)=>{
        if(visible&&!visible(values))return null
        if(choices && demo.draw)return <label key={label}>{label}
          <select value={values[i]} onChange={e=>change(i,Number(e.target.value))}>
            {choices.map((name,j)=><option key={name} value={j}>{name}</option>)}
          </select></label>
        if(choices)return <div className={s.choices} role="group" aria-label={label} key={label}>
          {choices.map((name,j)=><button type="button" key={name} aria-pressed={values[i]===j} onClick={()=>change(i,j)}>{name}</button>)}
        </div>
        const digits=Math.max(...[min,max,step].map(n=>String(n).split('.')[1]?.length??0))
        return <label className={s.range} key={label}>
          <span>{label}<output>{values[i].toFixed(digits)}</output></span>
          <input aria-label={label} type="range" min={min} max={max} step={step} value={values[i]}
            onChange={e=>change(i,e.target.valueAsNumber)}/>
          <span aria-hidden="true">{min}<span>{max}</span></span>
        </label>
      })}
      {demo.draw && <button type="button" onClick={()=>set(demo.draw!())}><Dices/>重新抽样</button>}
    </div>
    <dl aria-live="polite" aria-atomic="true">{Object.entries(result.stats).map(([k,v])=>
      <div key={k}><dt>{k}</dt><dd>{v}</dd></div>)}</dl>
    {result.path&&<div className={s.path} aria-label="逐步揭晓的标准化得分">
      <div>冻结半径 q = 1</div>
      <ol>{Array.from({length:6},(_,i)=>{
        const value=result.path?.[i]
        return <li key={i}><div data-breach={value!==undefined&&value>1} data-hidden={value===undefined}
          style={{height:value===undefined?'100%':value*50+'%'}}><span>{value??'?'}</span></div>
          <span>{i+1}h</span></li>
      })}</ol>
    </div>}
    {result.plot&&<Plot {...result.plot}/>}
    {result.matrices&&<div className={s.matrices}>{Object.entries(result.matrices).map(([name,rows])=>
      <div key={name}>{name}
        {rows.map((row,j)=><div key={j}>{row.map((v,i)=>
          <span key={i} style={{background:v<0?'#fbe7d8':'rgba(30,130,95,'+(.05+.24*Math.min(v/2,1))+')'}}>{Number(v.toFixed(3))}</span>)}</div>)}
      </div>)}</div>}
    {result.bars&&<Bars bars={result.bars} floor={result.floor} ceiling={result.ceiling}/>}
    {result.caption&&<div className={s.caption}>{result.caption}</div>}
    <button type="button" className={s.original} aria-expanded={source} onClick={()=>show(!source)}>{source?'收起原始快照':'查看原始快照'}</button>
    {source&&<div className={s.source}>{children}</div>}
  </section>
}
