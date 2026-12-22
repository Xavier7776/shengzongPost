import { useEffect, useRef, useState, type ClipboardEvent } from 'react'
import { LoaderCircle, X } from 'lucide-react'
import { NoteDialog } from './NoteDialog'
import { message, request } from './client'
import { arrange, localLayout, maxLines, maxText, sourceLines, type Layout } from './text-layout'
import s from './textFormat.module.css'

type Props={
  initial:string; owner:number; ai:boolean; folders:string[]; currentTitle?:string; defaultFolder:string; offset:number
  close:()=>void
  save:(layout:Layout,formatted:ReturnType<typeof arrange>,append:boolean)=>Promise<void>
}

export function TextFormat({initial,owner,ai,folders,currentTitle,defaultFolder,offset,close,save}:Props) {
  const dialog=useRef<HTMLDialogElement>(null)
  const pending=useRef<AbortController | null>(null)
  const [source,setSource]=useState(initial)
  const [layout,setLayout]=useState<Layout>()
  const [preview,setPreview]=useState(!!initial)
  const [auto,setAuto]=useState(ai && !initial)
  const [waiting,setWaiting]=useState(false)
  const [saving,setSaving]=useState(false)
  const [error,setError]=useState('')
  const [folder,setFolder]=useState(defaultFolder)
  const [append,setAppend]=useState(false)
  const lines=source.length<=maxText?sourceLines(source):[]
  const invalid=source.length>maxText?'超过 16,000 字，请分批粘贴。':lines.length>maxLines?'超过 300 个段落，请分批粘贴。':source.includes('\0')?'请粘贴纯文字。':''
  const ready=!!lines.length && !invalid
  const plan=layout??localLayout(lines)
  const formatted=arrange(lines,plan,append?offset:0)
  const showTitle=!append || !currentTitle || (plan.kinds[0]==='title' && currentTitle!==plan.title)
  const showing=ready && preview
  useEffect(()=>{
    const el=dialog.current!
    el.showModal()
    if(!initial)el.querySelector('textarea')?.focus()
    return ()=>{pending.current?.abort(); el.close()}
  },[initial])

  async function run(text:string) {
    const controller=new AbortController()
    pending.current?.abort()
    pending.current=controller
    setError('')
    setWaiting(true)
    setPreview(true)
    try {
      const next=await request<Layout>('/format',{owner,text},controller.signal)
      if(!controller.signal.aborted)setLayout(next)
    } catch(err) {
      if(!controller.signal.aborted)setError(message(err)+' 已保留本地排版，可核对后保存或重试。')
    } finally {
      if(!controller.signal.aborted)setWaiting(false)
    }
  }
  function edit(value:string) {
    pending.current?.abort()
    setWaiting(false)
    setError('')
    setLayout(undefined)
    setSource(value)
    setPreview(false)
  }
  function paste(e:ClipboardEvent<HTMLTextAreaElement>) {
    const text=e.clipboardData.getData('text/plain')
    if(!text || saving)return
    e.preventDefault()
    const el=e.currentTarget
    const next=(source.slice(0,el.selectionStart)+text+source.slice(el.selectionEnd)).replace(/\r\n?/g,'\n')
    edit(next)
    if(!next.trim() || next.includes('\0') || next.length>maxText || sourceLines(next).length>maxLines)return
    if(auto)void run(next)
    else setPreview(true)
  }
  async function commit() {
    setSaving(true)
    try {await save({...plan,folder:folder||plan.folder},formatted,append)}
    catch(err) {setError(message(err));setSaving(false)}
  }
  return <NoteDialog ref={dialog} aria-labelledby="format-heading" className={s.dialog} busy={saving} dismiss={close}>
    <header>
      <h2 id="format-heading">AI 文字排版</h2>
      <button disabled={saving} aria-label="关闭文字排版" onClick={close}><X/></button>
    </header>
    <p className={s.hint}>{ai ? auto?'粘贴后自动发送给 DeepSeek 排版，只整理原文，不补写答案。':'文字留在本地。点击「AI 排版」才会发送给 DeepSeek。':'当前使用本地排版，保留原文中的问题与回答。'}</p>
    <div className={s.bar}>
      <button aria-pressed={!showing} onClick={()=>setPreview(false)}>原文</button>
      <button aria-pressed={showing} disabled={!ready} onClick={()=>setPreview(true)}>排版预览</button>
      {ai && <label><input type="checkbox" checked={auto} disabled={waiting || saving} onChange={e=>setAuto(e.target.checked)}/>粘贴后自动排版</label>}
    </div>
    {showing?<section className={s.preview} aria-label="排版预览" key={layout?'ai':'local'}>
      {showTitle && <h3>{plan.title}</h3>}
      {formatted.blocks.map(({kind,text},i)=>{
        if(kind==='question'||kind==='heading')return <h4 key={i}>{text}</h4>
        if(kind==='code')return <pre key={i}>{text}</pre>
        return <p key={i}>{kind==='answer' && <b>回答　</b>}{kind==='bullet' && '•　'}{text || <em>留空，保存后可填写</em>}</p>
      })}
    </section>:<textarea aria-label="待排版文字" value={source} onPaste={paste} readOnly={saving}
      onChange={e=>edit(e.target.value)} placeholder={'在这里粘贴答辩题、问答记录或学习资料…\n\n例如\n1. 为什么选择这个研究方向？\n答：已有方法的计算成本较高。\n2. 如何验证实验结果？'}/>}
    <div className={s.status} role="status">
      {invalid || error || (waiting?<><LoaderCircle className="animate-spin"/>DeepSeek 正在排版…</>:ready?
        (layout?'AI 排版':'本地排版')+' · '+(formatted.count?formatted.count+' 道题 · '+formatted.quiz.length+' 组完整问答':lines.length+' 个段落'):source.length+' / 16,000 字')}
    </div>
    <div className={s.destination}>
      {currentTitle!==undefined && <select aria-label="保存方式" value={append?'append':'new'} disabled={saving} onChange={e=>setAppend(e.target.value==='append')}>
        <option value="new">新建笔记</option><option value="append">追加到当前笔记</option>
      </select>}
      {append?<span title={currentTitle}>{currentTitle || '未命名笔记'}</span>:<label>目录
        <select aria-label="排版目录" value={folder} disabled={saving} onChange={e=>setFolder(e.target.value)}>
          <option value="">自动归档{ready?' · '+plan.folder:''}</option>
          {folders.map(f=><option key={f} value={f}>{f}</option>)}
        </select>
      </label>}
    </div>
    <footer>
      {ai && !layout && <button disabled={saving || !ready || waiting} onClick={()=>void run(source)}>{waiting?'排版中…':error?'重试 AI 排版':'AI 排版'}</button>}
      {waiting?<button onClick={()=>{pending.current?.abort();setWaiting(false)}}>改用本地排版</button>:
        <button className={s.save} disabled={!ready || saving} onClick={()=>showing?void commit():setPreview(true)}>
          {saving?'保存中…':!showing?'预览排版':append?'追加到笔记':'保存为笔记'}</button>}
    </footer>
  </NoteDialog>
}
