'use client'
import { useEffect,useRef,useState, type ComponentProps } from 'react'
import { WorkspaceDialogs } from './WorkspaceDialogs'
import Notes from './Notes'
import { startup } from './startup.mjs'
import { message,readResponse,request } from './client'

export type Session=Omit<ComponentProps<typeof Notes>,'startHome'|'desk'>
type StartupScript=HTMLScriptElement & { pendingSession?:Promise<Response | null> }

export default function Workspace({startHome=false,pending}:{startHome?:boolean;pending?:Promise<Response|null>}) {
  const script=useRef<StartupScript>(null)
  const [session,open]=useState<Session>()
  const [error,warn]=useState('')
  useEffect(()=>{
    let active=true
    async function init() {
      const early=await (pending ?? script.current?.pendingSession)
      if(!active) return
      const home=startHome && new URLSearchParams(location.search).get('view')!=='library'
      const load=async()=>active ? request<Session>(home?'/session?home=1':'/session',{}) : undefined
      // Client-side navigation doesn't run inline scripts. Use the same cross-tab lock.
      const data=early ? await readResponse<Session>(early)
        : await (navigator.locks ? navigator.locks.request('study-session',load) : load())
      if(active && data) open(data)
    }
    void init().catch(e=>{if(active)warn(message(e))})
    return ()=>{active=false}
  },[startHome,pending])
  if(session) return <WorkspaceDialogs><Notes key={session.owner} {...session} startHome={startHome}/></WorkspaceDialogs>
  return <main style={{display:'grid',height:'100dvh',placeItems:'center',background:'#f5f7fa',color:'#435368'}}>
    {startHome && !pending && <script ref={script} dangerouslySetInnerHTML={{__html:startup}}/>}
    <div role="status">{error || '正在打开知屿…'} {error && <button onClick={()=>location.reload()}>重试</button>}</div>
  </main>
}
