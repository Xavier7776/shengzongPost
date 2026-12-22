import { createContext, useCallback, useContext, useEffect, useId, useRef, useState, type ReactNode } from 'react'
import { Check, Folder, Plus, X } from 'lucide-react'
import { NoteDialog } from './NoteDialog'
import d from './dialogs.module.css'

type Options = {
  title:string
  detail?:string
  action?:string
  danger?:boolean
  input?:string
  initial?:string
  suggestions?:string[]
  folders?:string[]
  current?:string
}
type Decide = (options:Options)=>Promise<string|null>
const DialogContext=createContext<Decide>(async()=>null)
export const useDecision=()=>useContext(DialogContext)

export function WorkspaceDialogs({children}:{children:ReactNode}) {
  const [dialog,set]=useState<Options|null>(null)
  const pending=useRef<((answer:string|null)=>void)|null>(null)
  const decide=useCallback<Decide>(options=>new Promise(resolve=>{
    pending.current?.(null)
    pending.current=resolve
    set(options)
  }),[])
  function finish(answer:string|null) {
    pending.current?.(answer)
    pending.current=null
    set(null)
  }
  return <DialogContext.Provider value={decide}>
    {children}
    {dialog && <WorkspaceDialog options={dialog} finish={finish}/>}
  </DialogContext.Provider>
}

function WorkspaceDialog({options,finish}:{options:Options;finish:(answer:string|null)=>void}) {
  const {folders,current,detail,action,danger,input,initial,suggestions}=options
  const [choose,setChoose]=useState(current!==undefined)
  const [name,change]=useState(initial??'')
  const field=useRef<HTMLInputElement>(null)
  const dialog=useRef<HTMLDialogElement>(null)
  const heading=useId()
  const trimmed=name.trim()
  const duplicate=folders?.some(f=>f.toLowerCase()===trimmed.toLowerCase())
  const invalid=!!folders && (!trimmed || duplicate) || !!input && !trimmed
  useEffect(()=>{
    const element=dialog.current!
    element.showModal()
    return ()=>element.close()
  },[])
  useEffect(()=>{field.current?.focus()},[choose])
  function done(value:string|null) {
    dialog.current?.close()
    finish(value)
  }
  return <NoteDialog ref={dialog} className={d.window} aria-labelledby={heading} dismiss={()=>done(null)}>
    <form onSubmit={e=>{e.preventDefault();if(!invalid && !choose)done(folders||input?trimmed:'ok')}}>
      <header><h2 id={heading}>{choose?'移动到目录':options.title}</h2>
        <button type="button" aria-label="关闭窗口" onClick={()=>done(null)}><X/></button>
      </header>
      {choose ? <>
        <div className={d.list}>
          {['',...folders??[]].map(folder=><button type="button" key={folder} aria-pressed={folder===current}
            onClick={()=>done(folder)}><Folder/><span>{folder||'未分类'}</span>{folder===current && <Check/>}</button>)}
        </div>
        <button className={d.create} type="button" onClick={()=>setChoose(false)}><Plus/>新建目录</button>
      </> : <>
        {detail && <p>{detail}</p>}
        {(folders || input) && <>
          <input aria-label={input||"目录名称"} ref={field} value={name} maxLength={input?32:60} placeholder={input||"目录名称"}
            autoComplete="off" onChange={e=>change(e.target.value)} onKeyDown={e=>{
              if(e.key==='Enter' && e.nativeEvent.isComposing)e.preventDefault()
            }}/>
          <div className={d.hint}><span role="status">{duplicate?'这个目录已存在':''}</span>{name.length} / {input?32:60}</div>
          {suggestions && <div className={d.tags}>{suggestions.filter(t=>t.includes(trimmed)).map(tag=>
            <button key={tag} type="button" onClick={()=>{change(tag);field.current?.focus()}}>{tag}</button>)}</div>}
        </>}
        <footer>
          <button type="button" onClick={()=>done(null)}>取消</button>
          <button className={danger?d.danger:d.submit} type="submit" disabled={invalid}>{action}</button>
        </footer>
      </>}
    </form>
  </NoteDialog>
}
