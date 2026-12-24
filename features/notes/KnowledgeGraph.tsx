import { useEffect, useMemo, useRef, useState } from 'react'
import { ArrowLeft, ArrowUpRight, FileText, Folder, Link2, Link2Off, Maximize, Minus, PanelLeft, PanelRight, Plus, RotateCcw, Search } from 'lucide-react'
import { message, request } from './client'
import type { Entry } from './model'
import type { Edge } from './workspace'
import { startMotion, stepMotion, type Motion } from './graph-motion'
import { layout, neighbours, type Point } from './graph-layout'
import g from './graph.module.css'
import s from './notes.module.css'

type Props = {
  owner:number; entries:Entry[]; active:string; jump:(id:string)=>void; close:()=>void
  toggleLeft:()=>void; toggleRight:()=>void; onLinksChanged:()=>void; activity:number
}
type Drag = { pointer:number; start:Point; origin:Point; motion?:Motion; scale:number }
const zero={x:0,y:0}
export default function Graph({owner,entries,active,jump,close,toggleLeft,toggleRight,onLinksChanged,activity}:Props) {
  const region=useRef<HTMLElement>(null)
  const surface=useRef<HTMLDivElement>(null)
  const drag=useRef<Drag|null>(null)
  const moved=useRef(false)
  const frame=useRef(0)
  useEffect(()=>()=>cancelAnimationFrame(frame.current),[])
  function halt() {
    cancelAnimationFrame(frame.current)
    frame.current=0
  }
  function animate(motion:Motion) {
    if(frame.current)return
    const instant=window.matchMedia('(prefers-reduced-motion: reduce)').matches
    let previous:number | undefined
    function tick(now:number) {
      const {next,active}=stepMotion(motion,previous===undefined?16:now-previous,instant)
      move(next)
      previous=now
      frame.current=active?requestAnimationFrame(tick):0
    }
    frame.current=requestAnimationFrame(tick)
  }
  const [shifts,move]=useState(()=>new Map<string,Point>())
  const [area,resize]=useState({width:1,height:1})
  const [edges,setEdges]=useState<Edge[]>([])
  const [status,setStatus]=useState('')
  const [working,work]=useState(true)
  const [focus,select]=useState(active || entries[0]?.id || '')
  const [query,search]=useState('')
  const [filter,scope]=useState('*')
  const [local,nearby]=useState(false)
  const [zoom,scale]=useState(1)
  const [offset,pan]=useState(zero)
  const [anchor,pin]=useState(active || entries[0]?.id || '')
  const folders=useMemo(()=>Array.from(new Set(entries.map(n=>n.folder))),[entries])
  const filtered=useMemo(()=>{
    const ids=new Set([anchor,...neighbours(edges,anchor)])
    return entries.filter(n=>(filter==='*' || '='+n.folder===filter) && (!local || ids.has(n.id)))
  },[entries,anchor,local,filter,edges])
  const compact=area.width<620
  const base=useMemo(()=>layout(filtered,compact),[filtered,compact])
  const map=useMemo(()=>{
    if(!shifts.size)return base
    const nodes=new Map(base.nodes)
    for(const [id,delta] of shifts) {
      const node=base.nodes.get(id)
      if(node)nodes.set(id,{...node,x:node.x+delta.x,y:node.y+delta.y})
    }
    return {...base,nodes}
  },[base,shifts])
  const fit=Math.min(1.25,area.width/map.width,area.height/map.height)
  const k=fit*zoom
  const current=useMemo(()=>entries.find(n=>n.id===focus),[entries,focus])
  const visible=useMemo(()=>edges.filter(e=>base.nodes.has(e.a)&&base.nodes.has(e.b)),[edges,base])
  const linked=useMemo(()=>new Set(neighbours(edges,focus)),[edges,focus])
  const matches=useMemo(()=>{
    const term=query.trim().toLowerCase()
    return term?entries.filter(n=>(n.title+' '+n.folder).toLowerCase().includes(term)):entries
  },[entries,query])
  useEffect(()=>{
    region.current?.focus({preventScroll:true})
    const observer=new ResizeObserver(([entry])=>resize({width:entry.contentRect.width,height:entry.contentRect.height}))
    observer.observe(surface.current!)
    return ()=>observer.disconnect()
  },[])
  // The assistant can change links while the graph is visible.
  useEffect(()=>{
    const controller=new AbortController()
    request<Edge[]>('/learn?type=graph',undefined,controller.signal).then(setEdges).catch(err=>{
      if (!controller.signal.aborted) setStatus(message(err))
    }).finally(()=>{if (!controller.signal.aborted) work(false)})
    return ()=>controller.abort()
  },[activity])
  function reset() { halt();scale(1);pan(zero) }
  function fitView() {
    if(!shifts.size || !map.nodes.size)return reset()
    let left=Infinity,right=-Infinity,top=Infinity,bottom=-Infinity
    for(const {x,y} of map.nodes.values()) {
      left=Math.min(left,x-90);right=Math.max(right,x+90)
      top=Math.min(top,y-40);bottom=Math.max(bottom,y+90)
    }
    const factor=Math.min(1.25,area.width/(right-left),area.height/(bottom-top))
    scale(factor/fit)
    pan({x:-(left+right)*factor/2,y:(map.height-top-bottom)*factor/2})
  }
  function magnify(value:number,point=zero) {
    if(drag.current || !fit)return
    const next=Math.min(Math.max(3,1.6/fit),Math.max(.45,zoom*value))
    pan({x:point.x+(offset.x-point.x)*next/zoom,y:point.y+(offset.y-point.y)*next/zoom})
    scale(next)
  }
  function choose(id:string) {
    select(id)
    search('')
    const node=map.nodes.get(id)
    if (!node) { scope('*');nearby(false);reset();return }
    const desired=Math.max(k,.9)
    scale(desired/fit)
    pan({x:-node.x*desired,y:(map.height/2-node.y)*desired})
  }
  function subset(value:string) {
    const first=entries.find(n=>value==='*'||'='+n.folder===value)
    if (value!=='*' && '='+current?.folder!==value && first) select(first.id)
    scope(value);nearby(false);reset()
  }
  async function connect(other:string,enabled:boolean) {
    work(true)
    setStatus('')
    try {
      await request('/learn',{type:'link',owner,id:focus,other,enabled})
      setEdges(list=>enabled ? [...list,{a:focus,b:other}] : list.filter(e=>![e.a,e.b].includes(focus)||![e.a,e.b].includes(other)))
      onLinksChanged()
      if (local && !enabled) {nearby(false);reset()}
    } catch(err) {setStatus(message(err))}
    finally {work(false)}
  }
  function line(edge:Edge,index:number,stem:boolean) {
    const a=map.nodes.get(edge.a)!,b=map.nodes.get(edge.b)!
    const path='M '+a.x+' '+a.y+(stem?' L ':' Q '+((a.x+b.x)/2)+' '+((a.y+b.y)/2-58)+' ')+b.x+' '+b.y
    return <path key={(stem?'s':'l')+index} d={path} fill="none"
      stroke={stem?'#aab8b0':edge.a===focus || edge.b===focus?'#314c40':'#778c81'}
      strokeWidth={stem?1.2:2} strokeDasharray={stem?'4 6':undefined} vectorEffect="non-scaling-stroke"/>
  }
  return <section className={g.graph} aria-label="知识图谱" ref={region} tabIndex={-1}>
    <header className={s.meta}>
      <button className={s.openLeft} title="笔记目录" onClick={toggleLeft}><PanelLeft/></button>
      <button className={s.returnHome} title="退出知识图谱，返回上一页 (Esc)" aria-label="关闭知识图谱" onClick={close}><ArrowLeft/></button>
      <b>知识图谱</b>
      <small>{filtered.length} 篇笔记 · {visible.length} 条关联</small>
      <button className={s.openRight} title="AI 助手" onClick={toggleRight}><PanelRight/></button>
    </header>
    <div className={g.grid}>
      <section>
        <div className={g.bar}>
          <div className={g.search}><label><Search/><input type="search" aria-label="搜索图谱" placeholder="搜索图谱" value={query}
            onKeyDown={e=>{
              if(e.nativeEvent.isComposing)return
              if(e.key==='Escape' && query){e.preventDefault();search('')}
              if(e.key==='Enter' && matches[0])choose(matches[0].id)
            }} onChange={e=>search(e.target.value)}/></label>
            {query && <div>{matches.slice(0,15).map(n=><button key={n.id} onClick={()=>choose(n.id)}>{n.title||'未命名笔记'}</button>)}
              {!matches.length && <small>没有匹配的笔记</small>}</div>}
          </div>
          <select aria-label="图谱目录" value={filter} onChange={e=>subset(e.target.value)}><option value="*">全部目录</option>
            {folders.map(f=><option key={f} value={'='+f}>{f||'未分类'}</option>)}</select>
          <button aria-pressed={local} disabled={!current} onClick={()=>{pin(focus);nearby(!local);scope('*');reset()}}>仅相邻</button>
        </div>
        <div className={g.canvas} ref={surface} onWheel={e=>{
          const rect=e.currentTarget.getBoundingClientRect()
          magnify(e.deltaY>0?.87:1.15,{x:e.clientX-rect.left-rect.width/2,y:e.clientY-rect.top-rect.height/2})
        }} onPointerDown={e=>{
          if(e.button!==0 || !e.isPrimary || !k)return
          const button=(e.target as Element).closest('button')
          const node=button?.dataset.node
          halt()
          const motion=node?startMotion(node,map.nodes,visible,map.stems,shifts):undefined
          moved.current=false
          drag.current={pointer:e.pointerId,motion,start:{x:e.clientX,y:e.clientY},origin:offset,scale:node?k:1}
          const target=button??e.currentTarget
          target.setPointerCapture(e.pointerId)
        }} onPointerMove={e=>{
          const d=drag.current
          if(!d || d.pointer!==e.pointerId)return
          const dx=e.clientX-d.start.x,dy=e.clientY-d.start.y
          if(!moved.current && Math.hypot(dx,dy)<4)return
          moved.current=true
          // Canvas panning is in screen pixels. Nodes live in the scaled graph.
          if(d.motion) {
            d.motion.delta={x:dx/d.scale,y:dy/d.scale}
            animate(d.motion)
          } else pan({x:d.origin.x+dx,y:d.origin.y+dy})
        }} onLostPointerCapture={e=>{
          if(drag.current?.pointer===e.pointerId)drag.current=null
        }} onClickCapture={e=>{
          if(e.detail && moved.current){e.preventDefault();e.stopPropagation()}
        }}>
          <div className={g.world} style={{transform:'translate('+offset.x+'px,'+offset.y+'px) scale('+k+') translateY('+(-map.height/2)+'px)'}}>
            <svg aria-hidden="true" width="1" height="1">{map.stems.map((e,i)=>line(e,i,true))}{visible.map((e,i)=>line(e,i,false))}</svg>
            {Array.from(map.nodes.values()).map(n=><button type="button" key={n.key} data-node={n.key}
              className={n.group?g.hub:g.dot} style={{left:n.x,top:n.y}} aria-pressed={n.key===focus}
              title={n.name} data-near={linked.has(n.key)} onClick={()=>{
                if (n.group) subset('='+n.key.slice(7))
                else if (k<.65) choose(n.key)
                else select(n.key)
              }}>
              <i>{n.group && <Folder/>}</i><span>{n.name}</span>
            </button>)}
          </div>
          {!entries.length && <p>保存笔记后，图谱会在这里出现。</p>}
        </div>
        <footer><small><i/>双向关联 <i/>目录归属</small>
          <button title="缩小" onClick={()=>magnify(.8)}><Minus/></button>
          {shifts.size>0 && <button title="恢复自动布局" onClick={()=>{move(new Map());reset()}}><RotateCcw/></button>}
          <button title="适应画布" onClick={fitView}><Maximize/></button>
          <button title="放大" onClick={()=>magnify(1.25)}><Plus/></button>
        </footer>
      </section>
      <div className={g.detail}>
        {current && <>
          <small><Folder/>{current.folder || '未分类'}</small><h2>{current.title||'未命名笔记'}</h2>
          <button className={s.primary} onClick={()=>jump(focus)}>打开笔记<ArrowUpRight/></button>
          <h3>双向关联 <small>{linked.size}</small></h3>
          {entries.filter(t=>linked.has(t.id)).map(n=><div key={n.id}>
            <button onClick={()=>choose(n.id)}><FileText/><span>{n.title||'未命名笔记'}</span></button>
            <button title="取消关联" disabled={working} onClick={()=>void connect(n.id,false)}><Link2Off/></button></div>)}
          <label><Link2/>添加关联<select aria-label="图谱添加关联" disabled={working} value="" onChange={e=>void connect(e.target.value,true)}>
            <option disabled value="">选择笔记</option>
            {entries.filter(n=>n.id!==focus && !linked.has(n.id)).map(n=><option key={n.id} value={n.id}>{n.title||'未命名笔记'}</option>)}
          </select></label>
        </>}
        {status && <p role="alert">{status}</p>}
      </div>
    </div>
  </section>
}
