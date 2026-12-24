import './standalone.css'
import { createRoot } from 'react-dom/client'
import Workspace from './NotesWorkspace'

const start=document.getElementById('notes-start') as HTMLScriptElement & {pendingSession?:Promise<Response|null>}
const pending=start.pendingSession
delete start.pendingSession

const container=document.getElementById('workspace')!
const root=createRoot(container,{
  onUncaughtError(error) {
    console.error('知屿加载失败',error)
    const retry=document.createElement('button')
    retry.textContent='加载失败，点击重试'
    retry.onclick=()=>location.reload()
    container.replaceChildren(retry)
  },
})
root.render(<Workspace startHome pending={pending}/>)
