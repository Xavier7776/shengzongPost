'use client'
import { useEffect,useState, type ComponentProps } from 'react'
import { WorkspaceDialogs } from './WorkspaceDialogs'
import Notes from './Notes'
import { message,request } from './client'

type Session=Omit<ComponentProps<typeof Notes>,'startHome'>
export default function Workspace({startHome=false}:{startHome?:boolean}) {
  const [session,open]=useState<Session>()
  const [error,warn]=useState('')
  useEffect(()=>{
    let active=true
    async function init() {
      if(!active) return
      const data=await request<Session>('/session',{})
      if(active) open(data)
    }
    const ready=navigator.locks ? navigator.locks.request('study-session',init) : Promise.resolve().then(init)
    void ready.catch(e=>{if(active)warn(message(e))})
    return ()=>{active=false}
  },[])
  if(session) return <WorkspaceDialogs><Notes key={session.owner} {...session} startHome={startHome}/></WorkspaceDialogs>
  return <main style={{display:'grid',height:'100dvh',placeItems:'center',background:'#fafbf9',color:'#3e5147'}}>
    <div role="status">{error || '正在打开知屿…'} {error && <button onClick={()=>location.reload()}>重试</button>}</div>
  </main>
}
