import { useDecision } from './WorkspaceDialogs'
import { useEffect, useState } from 'react'
import { ArrowLeft, ArrowUp, ChevronDown, CornerDownRight, History, Plus, Search, Trash2 } from 'lucide-react'
import { message, request } from './client'
import { Feedback, useRead, useTask, type Props } from './learning-ui'
import { scopes, type Conversation, type Scope, type Thread, type Turn } from './workspace'
import s from './notes.module.css'

const date = new Intl.DateTimeFormat('zh-CN',{month:'numeric',day:'numeric',hour:'2-digit',minute:'2-digit'})
function HistoryList({open,close,owner,removed}:{open:(id:string)=>void;close:()=>void;owner:number;removed:(id:string)=>void}) {
  const [query,search] = useState('')
  const [offset,page] = useState(0)
  const [tick,refresh] = useState(0)
  const {data,error} = useRead<Thread[]>('/learn?type=threads&offset='+offset+'&q='+encodeURIComponent(query),String(tick))
  const task = useTask()
  const decide=useDecision()
  async function remove(row:Thread) {
    if (!await decide({title:'删除这段问答？',detail:'这段会话及全部追问将被删除，原笔记会保留。',action:'删除会话',danger:true})) return
    void task.run(async signal=>{
      await request('/learn',{type:'removeThread',owner,id:row.id,turns:row.turns},signal)
      if (data?.length === 1) page(Math.max(0,offset-20))
      refresh(v=>v+1)
      removed(row.id)
    })
  }
  return <>
    <div className={s.row}><button onClick={close}><ArrowLeft/>返回问答</button><b>问答历史</b></div>
    <label className={s.lookup}><Search/><input aria-label="搜索问答" placeholder="搜索问题或回答" type="search" maxLength={100}
      value={query} onChange={e=>{ search(e.target.value); page(0) }}/></label>
    <Feedback error={error || task.error} loading={!data ? '读取历史…':''}/>
    {data?.length === 0 && <p className={s.hint}>{query?'没有匹配的问答。':'还没有保存的问答。'}</p>}
    {data?.slice(0,20).map(t=><div className={s.relation} key={t.id}>
      <button disabled={task.working} onClick={()=>open(t.id)}><b>{t.title}</b>
        <small>{date.format(new Date(t.updated))} · {scopes[t.scope]} · {t.turns} 轮</small></button>
      <button disabled={task.working} title="删除会话" onClick={()=>remove(t)}><Trash2/></button>
    </div>)}
    <div className={s.row}>
      {offset>0 && <button onClick={()=>page(offset-20)}>上一页</button>}
      {data && data.length>20 && <button onClick={()=>page(offset+20)}>下一页</button>}
    </div>
  </>
}

export function Ask({owner,book,available,busy,jump}:Props) {
  const [range,scope] = useState<Scope>('all')
  const [draft,edit] = useState('')
  const [chat,setChat] = useState<Conversation | null>(null)
  const [history,browse] = useState(false)
  const [loading,load] = useState(true)
  const [failure,fail] = useState('')
  const {working,error,run} = useTask()
  const {id,quiz} = book.note
  const anchor = chat?.anchor ?? id
  const disabled = working || loading
  const last = chat?.messages[0]
  const prior = chat?.messages.slice(1) ?? []
  const title = book.items.find(n=>n.id===anchor)?.title
  useEffect(()=>{
    const controller = new AbortController()
    const {signal} = controller
    async function restore() {
      const list = await request<Thread[]>('/learn?type=threads',undefined,signal)
      if (!list.length) return
      const current = await request<Conversation>('/learn?type=thread&id='+list[0].id,undefined,signal)
      if (!signal.aborted) { setChat(current); scope(current.scope) }
    }
    void restore().catch(e=>{if (!signal.aborted) fail(message(e))}).finally(()=>{if (!signal.aborted) load(false)})
    return ()=>controller.abort()
  },[])
  function start(next:Scope) { scope(next); setChat(null); edit(''); fail('') }
  function open(thread:string) {
    browse(false)
    void run(async signal=>{
      const current = await request<Conversation>('/learn?type=thread&id='+thread,undefined,signal)
      start(current.scope)
      setChat(current)
    })
  }
  function older() {
    if (!chat) return
    void run(async signal=>{
      const current = await request<Conversation>('/learn?type=thread&id='+chat.id+'&before='+chat.messages.at(-1)?.seq,undefined,signal)
      setChat({...chat,messages:[...chat.messages,...current.messages]})
    })
  }
  function ask() {
    const question = draft.trim()
    if (!available || !question || busy || disabled || (range!=='all' && !anchor)) return
    void run(async signal=>{
      await book.flush()
      const result = await request<{id:string;message:Turn}>('/learn',{owner,type:'ask',id:range==='all' ? id || null : anchor,
        range,question,thread:chat?.id,turns:chat?.turns},signal)
      setChat({id:result.id,scope:range,anchor:range==='all'?null:anchor,title:chat?.title ?? question,
        turns:result.message.seq,updated:result.message.created,messages:[result.message,...(chat?.messages ?? [])]})
      edit('')
      fail('')
    })
  }
  function turn(t:Turn) {
    return <div className={s.turn} key={t.seq}>
      <small>第 {t.seq} 轮 · {date.format(new Date(t.created))}</small>
      <b>{t.question}</b>
      <p>{t.answer}</p>
      {t.sources.map((ref,i)=>{
        const entry = book.items.find(n=>n.id===ref.id)
        return <button key={i} className={s.source} disabled={busy || !entry} onClick={()=>jump(ref.id,ref.quote)}>
          <b><CornerDownRight/>{entry?.title || ref.title || '未命名笔记'}{!entry && ' · 已删除'}</b><small>{ref.quote}</small>
        </button>
      })}
    </div>
  }
  if (history) return <HistoryList owner={owner} open={open} close={()=>browse(false)} removed={key=>{if(key===chat?.id) start('all')}}/>
  return <>
    <div className={s.row}>
      <button disabled={disabled} onClick={()=>browse(true)}><History/>问答历史</button>
      <button disabled={disabled} onClick={()=>start(range)}><Plus/>新对话</button>
    </div>
    <label className={s.mode}>提问范围<select aria-label="提问范围" value={range} disabled={disabled}
      onChange={e=>start(e.target.value as Scope)}>
      {Object.entries(scopes).map(([key,label])=><option key={key} value={key}>{label}</option>)}
    </select><ChevronDown/></label>
    {chat?.anchor && <button className={s.origin} disabled={busy} onClick={()=>jump(anchor)}><CornerDownRight/><span>{title || '未命名笔记'}</span></button>}
    <form className={s.composer} onSubmit={e=>{e.preventDefault(); ask()}}>
      <textarea aria-label="向笔记提问" maxLength={600} rows={3} placeholder={last?'继续追问…':'想从笔记里了解什么？'} value={draft}
        disabled={!available || disabled} onChange={e=>edit(e.target.value)}
        onKeyDown={e=>{if(e.key==='Enter' && !e.shiftKey && !e.nativeEvent.isComposing){e.preventDefault();ask()}}}/>
      <div><small>DeepSeek V4.1 Flash</small><button type="submit" title="发送问题"
        disabled={!available || !draft.trim() || disabled || busy || (range!=='all' && !anchor)}><ArrowUp/></button></div>
    </form>
    <p className={s.hint}>{!available?'尚未配置 DeepSeek。':range!=='all' && !anchor?'请先保存当前笔记。':'自动保存会话。发送问题、上一轮问答及命中的正文片段。'}</p>
    <Feedback error={error || failure} loading={loading?'正在恢复会话…':working?'正在查阅笔记…':''}/>
    {!last && range==='linked' && available && anchor && <button className={s.prompt} disabled={disabled}
      onClick={()=>edit('当前笔记和已关联的笔记有什么联系？请结合各篇原文说明。')}><CornerDownRight/>这些笔记有什么联系？</button>}
    {last && chat ? <>
      {turn(last)}
      {prior.length>0 && <details><summary>之前的问答 · {chat.turns-1}</summary>
        {prior.map(turn)}
        {chat.messages.length<chat.turns && <button disabled={working} onClick={older}>加载更早的问答</button>}
      </details>}
    </> : available && quiz.slice(0,2).map((q,i)=><button disabled={disabled} className={s.prompt} key={i}
      onClick={()=>edit(q.question.slice(0,600))}><CornerDownRight/>{q.question}</button>)}
  </>
}
