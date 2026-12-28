import { useCallback, useEffect, useRef, useState } from 'react'
import { chinaDate } from '@/lib/learn/document'
import { validId, type Question } from '../questions/model'
import { practiceStats } from './model'
import { titleLimit, validGrade, type Grade, type SyncData } from './sync-model'

async function request(owner:number, body:object):Promise<SyncData> {
  const response=await fetch('/api/admin/desk-sync',{
    method:'POST',headers:{'Content-Type':'application/json'},cache:'no-store',
    body:JSON.stringify({owner,...body}),
  })
  const result=await response.json()
  if(!response.ok || typeof result.count!=='number')throw Error(result.error||'同步失败，请重试。')
  return result
}

const queueKey=(owner:number,id:string)=>'zhiyu.pending.'+owner+'.'+id

// Only unacknowledged events stay on disk. Two tabs may upload the same event.
export function pendingBatch(owner:number, memory:Map<string,Grade>) {
  const grades=new Map(memory)
  const links:Record<string,string>={}
  const keys=new Map<string,string>()
  const legacy='zhiyu.round.v1.'+owner+'.'
  const prefix=queueKey(owner,'')
  const linkKey='zhiyu.links.v1.'+owner
  try {
    for(const key of Object.keys(localStorage)){
      if(key.startsWith(prefix)){
        try {
          const value=JSON.parse(localStorage.getItem(key)??'null')
          if(validGrade(value) && key===prefix+value.id)grades.set(value.id,value)
        }catch{continue}
      }else if(key.startsWith(legacy)){
        const day=key.slice(legacy.length)
        const deviceKey='zhiyu.import.v1.'+owner
        let device=localStorage.getItem(deviceKey)
        if(!validId(device)){device=crypto.randomUUID();localStorage.setItem(deviceKey,device)}
        const grade={...practiceStats(key),day,id:device+':'+day}
        if(validGrade(grade)){grades.set(grade.id,grade);keys.set(grade.id,key)}
      }
    }
    const saved=JSON.parse(localStorage.getItem(linkKey)??'{}')
    for(const [q,n] of Object.entries(saved))if(validId(q)&&validId(n))links[q]=n
  }catch{ /* Continue with in-memory events when browser storage is unavailable. */ }
  // Leave space for the owner, links and envelope under the route's 64 KB limit.
  const batch={grades:[] as Grade[],links:Object.fromEntries(Object.entries(links).slice(0,200))}
  const encoder=new TextEncoder()
  let bytes=encoder.encode(JSON.stringify(batch.links)).length
  for(const grade of grades.values()){
    bytes+=encoder.encode(JSON.stringify(grade)).length+1
    if(bytes>63000 || batch.grades.length===200)break
    batch.grades.push(grade)
  }
  return {batch,more:grades.size>batch.grades.length||Object.keys(links).length>200,acknowledge(){
    for(const grade of batch.grades){
      memory.delete(grade.id)
      try{localStorage.removeItem(keys.get(grade.id)??prefix+grade.id)}catch{}
    }
    if(!Object.keys(batch.links).length)return
    try{
      const rest=JSON.parse(localStorage.getItem(linkKey)??'{}')
      for(const [q,n] of Object.entries(batch.links))if(rest[q]===n)delete rest[q]
      if(Object.keys(rest).length)localStorage.setItem(linkKey,JSON.stringify(rest))
      else localStorage.removeItem(linkKey)
    }catch{}
  }}
}

export function useStudySync(owner:number,today:string){
  const [snapshot,setSnapshot]=useState<SyncData>()
  const [failed,fail]=useState(false)
  const [pending,setPending]=useState(0)
  const memory=useRef(new Map<string,Grade>())
  const running=useRef(false)
  const dirty=useRef(false)
  const version=useRef(0)

  const refresh=useCallback(async()=>{
    if(running.current){dirty.current=true;return}
    running.current=true
    try{
      do{
        dirty.current=false
        const seq=version.current
        const read=()=>pendingBatch(owner,memory.current)
        const {batch,more,acknowledge}=navigator.locks
          ? await navigator.locks.request('zhiyu.import.'+owner,read) : read()
        const result=await request(owner,{type:'sync',...batch})
        acknowledge()
        setPending(memory.current.size)
        if(seq===version.current)setSnapshot(result)
        else dirty.current=true
        if(more)dirty.current=true
      }while(dirty.current)
      fail(false)
    }catch{fail(true)}
    finally{running.current=false}
  },[owner])

  useEffect(()=>{
    const sync=()=>{if(document.visibilityState!=='hidden')void refresh()}
    sync()
    const interval=setInterval(sync,30000)
    window.addEventListener('online',sync)
    window.addEventListener('focus',sync)
    document.addEventListener('visibilitychange',sync)
    return ()=>{
      clearInterval(interval)
      window.removeEventListener('online',sync)
      window.removeEventListener('focus',sync)
      document.removeEventListener('visibilitychange',sync)
    }
  },[today,refresh])

  function grade(question:Question,correct:boolean){
    const answeredAt=Date.now()
    const prompt=question.q.trim() || ['图片题',question.project,question.c].filter(Boolean).join(' · ')
    const title=prompt.replace(/\s+/g,' ').slice(0,titleLimit).replace(/[\uD800-\uDBFF]$/,'')
    const event={id:crypto.randomUUID(),day:chinaDate(new Date(answeredAt)),count:1,correct:Number(correct),
      question:question.id,title,answeredAt}
    memory.current.set(event.id,event)
    setPending(memory.current.size)
    try{localStorage.setItem(queueKey(owner,event.id),JSON.stringify(event))}catch{}
    void refresh()
  }
  async function link(question:string,note?:string){
    const previous=snapshot?.links[question]??null
    try{
      const result=await request(owner,{type:'link',question,note:note??null,previous})
      version.current++
      setSnapshot(result)
    }catch(e){void refresh();throw e}
  }
  return {refresh,grade,link,links:snapshot?.links??{},stats:snapshot?.day===today?snapshot:undefined,failed,pending}
}
