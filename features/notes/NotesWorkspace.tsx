'use client'
import { useEffect,useState, type ComponentProps } from 'react'
import { WorkspaceDialogs } from './WorkspaceDialogs'
import { message,request } from './client'

type Notes=typeof import('./Notes').default
type Session=Omit<ComponentProps<Notes>,'startHome'>
export default function Workspace({startHome=false}:{startHome?:boolean}) {
  const [workspace,open]=useState<{Notes:Notes;session:Session}>()
  const [error,warn]=useState('')
  useEffect(()=>{
    let active=true
    const init=async()=>active ? request<Session>('/session',{}) : undefined
    // Only serialize cookie creation across tabs. Download the UI during the request.
    const ready=navigator.locks ? navigator.locks.request('study-session',init) : Promise.resolve().then(init)
    void Promise.all([ready,import('./Notes')]).then(([session,module])=>{
      if(active && session) open({session,Notes:module.default})
    }).catch(e=>{if(active)warn(message(e))})
    return ()=>{active=false}
  },[])
  if(workspace) {
    const {Notes,session}=workspace
    return <WorkspaceDialogs><Notes key={session.owner} {...session} startHome={startHome}/></WorkspaceDialogs>
  }
  return <main style={{display:'grid',height:'100dvh',placeItems:'center',background:'#fafbf9',color:'#3e5147'}}>
    <div role="status">{error || '正在打开知屿…'} {error && <button onClick={()=>location.reload()}>重试</button>}</div>
  </main>
}
