import { useEffect, useRef, useState, type ReactNode } from 'react'
import { ArrowUpRight, X } from 'lucide-react'
import { message } from '../notes/client'
import type { Entry, Saved } from '../notes/model'
import { parseDraft, type Question } from '../questions/model'
import { save } from '../questions/client'
import s from './desk.module.css'

export function Dialog({title,children,close,locked=false,focusInput=true}:{
  title:string; children:ReactNode; close:()=>void; locked?:boolean;focusInput?:boolean
}) {
  const ref=useRef<HTMLDialogElement>(null)
  useEffect(()=>{
    const modal=ref.current!
    modal.showModal()
    if(focusInput)modal.querySelector<HTMLElement>('input,textarea')?.focus()
    return ()=>modal.close()
  },[focusInput])
  return <dialog className={s.dialog} ref={ref} aria-label={title}
    onCancel={e=>{e.preventDefault();if(!locked)close()}}>
    <header><h2>{title}</h2><button disabled={locked} aria-label="关闭" onClick={close}><X/></button></header>
    {children}
  </dialog>
}

function filter(query:string) {
  const words=query.trim().toLowerCase().split(/\s+/)
  return (...values:(string|undefined)[])=>{
    const text=values.join(' ').toLowerCase()
    return words.every(word=>text.includes(word))
  }
}
export function LinkNote({entries,item,current,select}:{
  entries?:Entry[]; item:Question; current?:string; select:(id?:string)=>Promise<void>
}) {
  const [busy,lock]=useState(false)
  const [error,warn]=useState('')
  async function change(id?:string){
    if(busy)return
    lock(true)
    try{await select(id)}catch(e){warn(message(e));lock(false)}
  }
  const [query,search]=useState('')
  const match=filter(query)
  return <>
    <p>{item.q.slice(0,100)||'图片题'}</p>
    <input type="search" aria-label="查找笔记" placeholder="查找笔记标题或文件夹" value={query} onChange={e=>search(e.target.value)}/>
    {error && <p role="alert">{error}</p>}
    {current && <button className={s.text} disabled={busy} onClick={()=>void change()}>解除关联</button>}
    <div className={s.results}>
      {entries?.filter(n=>match(n.title,n.folder)).map(n=><button key={n.id} disabled={busy} onClick={()=>void change(n.id)}>
        <span>{n.title||'未命名笔记'}<small>{n.folder}</small></span>{n.id===current?'已关联':<ArrowUpRight/>}</button>)}
      {!entries?.length && <p>暂无可用笔记</p>}
    </div>
  </>
}

export type Conversion={note:Saved;text:string;index?:number}
export function NewQuestion({source,owner,enabled,close,saved}:{
  source:Conversion;owner:number;enabled:boolean;close:()=>void;saved:(row:Question)=>void
}) {
  const {note,text,index}=source
  const quiz=note.quiz[index??0]
  const [q,ask]=useState(quiz?.question||'如何理解「'+(note.title||'这篇笔记')+'」？')
  const [a,answer]=useState(quiz?.answer||text.slice(0,32000))
  const [busy,lock]=useState(false)
  const [error,warn]=useState('')
  async function submit(){
    const draft=parseDraft({q:q.trim(),a:a.trim(),c:note.folder.slice(0,50)||'笔记自测',project:'知屿笔记'})
    if(!draft || busy)return
    lock(true)
    try{saved(await save(owner,draft,undefined,note.id))}
    catch(e){warn(message(e));lock(false)}
  }
  return <Dialog title="转为题目" close={close} locked={busy}>
    <p>{enabled?'保存到「知屿笔记」项目，并关联原笔记。':'题库暂时不可用，请稍后再试。'}</p>
    <label>题目<textarea rows={3} maxLength={8000} value={q} onChange={e=>ask(e.target.value)}/></label>
    <label>答案<textarea rows={7} maxLength={32000} value={a} onChange={e=>answer(e.target.value)}/></label>
    {error && <p role="alert">{error}</p>}
    <div className={s.actions}><button onClick={close} disabled={busy}>取消</button>
      <button className={s.blue} disabled={!enabled||busy||!q.trim()||!a.trim()} onClick={()=>void submit()}>{busy?'正在保存…':'保存到题库'}</button></div>
  </Dialog>
}
