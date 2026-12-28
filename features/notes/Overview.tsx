import { useCallback, useEffect, useRef, useState } from 'react'
import { ArrowRight, BookMarked, CircleCheck, Clock3, Route, CalendarDays, Check, ChevronRight, Circle, LoaderCircle, RefreshCw } from 'lucide-react'
import type { Entry } from './model'
import { thumbnailUrl, message, request } from './client'
import { planner } from '@/shared/rust/planner'
import { TreeView } from '@/shared/rust/View'
import type { Overview as Data, Step } from './insights'
import s from './notes.module.css'
import o from './overview.module.css'

const views=['知识总结','薄弱点','学习路径'] as const
type View=typeof views[number]
type Props = { previousRef:React.RefObject<{entries:Entry[];version:string;data:Data}|undefined>; initial?:Data; consume:(value:undefined)=>void; entries:Entry[]; browse:()=>void; view:View; setView:(value:View)=>void; shortcuts:React.ReactNode; owner:number; ai:boolean; version:string; busy:boolean; count:number; review:()=>void
  jump:(id:string,quote?:string)=>void; create:()=>void; upload:()=>void }
const today = new Intl.DateTimeFormat('zh-CN',{month:'long',day:'numeric',weekday:'long',timeZone:'Asia/Shanghai'})
const generatedTime=new Intl.DateTimeFormat('zh-CN',{month:'long',day:'numeric',hour:'2-digit',minute:'2-digit',timeZone:'Asia/Shanghai'})

export default function Overview({previousRef,initial,consume,entries,browse,view,setView,shortcuts,owner,ai,version,busy,count,review,jump,create,upload}:Props) {
  // The overview supplied by the session is ready for the very first paint.
  const firstOverview=useRef(initial)
  const [data,set]=useState<Data|undefined>(initial)
  const [error,warn]=useState('')
  const [generating,work]=useState(false)
  const [saving,save]=useState(false)
  const key='study.summary.'+owner
  const [auto,toggle]=useState(()=>{
    try {return ai && localStorage.getItem(key)==='on'} catch {return false}
  })
  const paused=auto && busy
  const active=useRef<AbortController|null>(null)
  const load=useCallback(async (type:'read'|'generate'|'refresh',signal:AbortSignal)=>{
    work(type!=='read')
    warn('')
    try {
      const result=await request<Data>('/insights',{owner,type},signal)
      if(!signal.aborted) {
        previousRef.current={entries,version,data:result}
        set(result)
      }
      return result
    } catch(err) { if(!signal.aborted) warn(message(err)) }
    finally { if(!signal.aborted) work(false) }
  },[owner,entries,version,previousRef])
  useEffect(()=>{
    const controller=new AbortController()
    active.current=controller
    const {signal}=controller
    void Promise.resolve().then(()=>{
      if(signal.aborted) return
      const first=firstOverview.current
      if(!first) {
        const last=previousRef.current
        if(last?.entries===entries && last.version===version)set(last.data)
        return load('read',signal)
      }
      previousRef.current={entries,version,data:first}
      firstOverview.current=undefined
      consume(undefined)
      return first
    }).then(result=>{
      if (result?.covered && !result.generated && auto && !paused && !signal.aborted) void load('generate',signal)
    })
    return ()=>controller.abort()
  },[load,auto,version,paused,entries,previousRef,consume])
  async function mark(step:Step) {
    save(true)
    try {
      await request('/insights',{type:'step',owner,id:step.id,revision:step.revision,done:!step.done})
      previousRef.current=undefined
      set(prev=>prev && {...prev,path:prev.path.map(n=>n.id===step.id?{...n,done:!n.done}:n)})
    } catch(err) {warn(message(err))}
    finally {save(false)}
  }
  function enable() {
    try { localStorage.setItem(key,auto?'off':'on') } catch { /* keep the session preference */ }
    toggle(!auto)
  }
  function act(action:string) {
    const [kind,index]=action.split('/')
    const i=Number(index)
    switch(kind) {
      case 'browse': return browse()
      case 'review': return review()
      case 'upload': return upload()
      case 'create': return create()
      case 'enable': return enable()
      case 'retry': return void load('read',active.current!.signal)
      case 'refresh': return void load('refresh',active.current!.signal)
      case 'point': {
        const point=data?.points[i]
        if(point)jump(point.id,point.quote)
        return
      }
      case 'weak': if(data?.weak[i])jump(data.weak[i].id); return
      case 'step': if(data?.path[i])jump(data.path[i].id); return
      case 'mark': if(data?.path[i])void mark(data.path[i]); return
      default: {
        const next=views.find(v=>v===kind)
        if(next)setView(next)
      }
    }
  }
  const covers=view==='知识总结' ? data?.points.map(p=>{
    const cover=entries.find(n=>n.id===p.id)?.cover
    return cover ? thumbnailUrl(p.id,cover) : null
  }) : []
  return <TreeView view="ui.overview" invoke={planner} onAction={act}
    state={{
      data,view,ai,auto,busy,generating,saving,error,count,covers,shortcuts:!!shortcuts,
      styles:o,primary:s.primary,errorStyle:s.error,
      date:today.format(new Date()).replace('星期',' · 星期'),
      generated:data?.generated ? generatedTime.format(new Date(data.generated)) : '',
    }}
    slots={{
      shortcuts,calendar:<CalendarDays/>,arrow:<ArrowRight/>,book:<BookMarked aria-hidden="true"/>,
      completed:<CircleCheck aria-hidden="true"/>,due:<Clock3 aria-hidden="true"/>,route:<Route aria-hidden="true"/>,
      spinner:<LoaderCircle className="animate-spin"/>,refresh:<RefreshCw/>,check:<Check/>,circle:<Circle/>,chevron:<ChevronRight/>,
    }}/>
}
