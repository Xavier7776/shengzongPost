'use client'
import { useEffect,useRef,useState, type ComponentProps } from 'react'
import { WorkspaceDialogs } from './WorkspaceDialogs'
import Notes from './Notes'
import { message,readResponse,request } from './client'

type Session=Omit<ComponentProps<typeof Notes>,'startHome'>
type StartupScript=HTMLScriptElement & { pendingSession?:Promise<Response | null> }

// On a direct visit start the authenticated POST while React is downloading.
// Keep the promise on this document's script element only, never in storage.
const startup=`(()=>{
  if(document.prerendering || location.pathname!=='/notes') return;
  const script=document.currentScript;
  const library=new URLSearchParams(location.search).get('view')==='library';
  const load=()=>fetch('/api/admin/notes/session'+(library?'':'?home=1'),{
    method:'POST',cache:'no-store',priority:'high',headers:{'Content-Type':'application/json'},body:'{}'
  });
  script.pendingSession=(navigator.locks?navigator.locks.request('study-session',load):load()).catch(()=>null);
})()`

export default function Workspace({startHome=false}:{startHome?:boolean}) {
  const script=useRef<StartupScript>(null)
  const [session,open]=useState<Session>()
  const [error,warn]=useState('')
  useEffect(()=>{
    let active=true
    async function init() {
      const early=await script.current?.pendingSession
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
  },[startHome])
  if(session) return <WorkspaceDialogs><Notes key={session.owner} {...session} startHome={startHome}/></WorkspaceDialogs>
  return <main style={{display:'grid',height:'100dvh',placeItems:'center',background:'#fafbf9',color:'#3e5147'}}>
    {startHome && <script ref={script} dangerouslySetInnerHTML={{__html:startup}}/>}
    <div role="status">{error || '正在打开知屿…'} {error && <button onClick={()=>location.reload()}>重试</button>}</div>
  </main>
}
