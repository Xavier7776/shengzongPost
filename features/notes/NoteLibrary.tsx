import { useEffect,useMemo,useRef,useState,type ReactNode } from 'react'
import { ArrowRight,Download,Folder,FolderInput,Plus,Search,Tag,Trash2,Upload,X } from 'lucide-react'
import More from '../desk/More'
import { studyFolders } from './categories'
import { thumbnailUrl,message,request } from './client'
import type { Entry } from './model'
import type { useLibrary } from './useLibrary'
import { keywords,matchNote,previewBatchSize,type Hit } from './collection-model'
import c from './library.module.css'

export type LibraryState=ReturnType<typeof useLibrary>
type Props={desk?:{directory:()=>void; extras:ReactNode}; currentId:string;showCreate:boolean;browse:(folder:string)=>void;lib:LibraryState;entries:Entry[];owner:number;folder:string;busy:boolean;open:(id:string,quote?:string)=>void
  create:()=>void;reset:()=>void;drop:()=>void}

const date=new Intl.DateTimeFormat('zh-CN',{year:'numeric',month:'short',day:'numeric'})
function highlight(value:string,pattern:RegExp|null) {
  if(!pattern) return value
  return value.split(pattern).map((s,i)=>i%2?<mark key={i}>{s}</mark>:s)
}

export function Library({desk,currentId,showCreate,browse,lib,entries,owner,folder,busy,open,create,reset,drop}:Props) {
  const [manage,setManage]=useState(false)
  const [tagsOpen,setTagsOpen]=useState(false)
  const batch=!desk || manage
  const {query,search,selected,select,tag,filterTag,searchBox,feedback,say}=lib
  const {results,setResults,previews,setPreviews}=lib
  const words=useMemo(()=>keywords(query),[query])
  const pattern=useMemo(()=>words.length?new RegExp('('+words.map(t=>t.replace(/[.*+?^${}()|[\]\\]/g,'\\$&')).join('|')+')','gi'):null,[words])
  const complete=results?.query===query && results.entries===entries?results.hits:undefined
  const ready=!words.length || !!complete
  const [error,warn]=useState('')
  const picker=useRef<HTMLInputElement>(null)
  const pendingOpen=useRef<string|null>(null)
  useEffect(()=>{
    if(ready)return
    const controller=new AbortController()
    const timer=setTimeout(()=>{
      void request<Hit[]>('/library',{owner,type:'search',query},controller.signal)
        .then(hits=>{if(!controller.signal.aborted){setResults({query,entries,hits});warn('')}})
        .catch(err=>{if(!controller.signal.aborted)warn(message(err))})
    },150)
    return ()=>{controller.abort();clearTimeout(timer)}
  },[owner,entries,query,ready,setResults])
  const hits=useMemo<{item:Entry;hit:Hit}[]>(()=>{
    const eligible=(item:Entry)=>(!folder || item.folder===folder) && (!tag || item.tags?.some(t=>t.toLowerCase()===tag.toLowerCase()))
    if(!words.length)return entries.filter(eligible).map(item=>({item,hit:{id:item.id,excerpt:''}}))
    if(!complete)return entries.flatMap(item=>{
      const hit=eligible(item) && matchNote(item,'',words)
      return hit?[{item,hit}]:[]
    }).sort((a,b)=>b.hit.rank-a.hit.rank)
    const byId=new Map(entries.map(n=>[n.id,n]))
    return complete.flatMap(hit=>{
      const item=byId.get(hit.id)
      return item && eligible(item)?[{item,hit}]:[]
    })
  },[entries,complete,folder,tag,words])

  const scope=JSON.stringify([query,folder,tag])
  const [page,setPage]=useState(()=>({scope,count:Math.max(previewBatchSize,hits.findIndex(h=>h.item.id===currentId)+1)}))
  const count=page.scope===scope?page.count:previewBatchSize
  const more=useRef<HTMLButtonElement>(null)
  useEffect(()=>{
    const button=more.current
    if(!button || !window.IntersectionObserver)return
    const observer=new IntersectionObserver(records=>{
      if(records.some(record=>record.isIntersecting))setPage({scope,count:count+previewBatchSize})
    },{rootMargin:'500px'})
    observer.observe(button)
    return ()=>observer.disconnect()
  },[scope,count,hits.length])
  const visible=useMemo(()=>hits.slice(0,count),[hits,count])
  const text=previews?.entries===entries?previews.text:undefined
  useEffect(()=>{
    if(words.length)return
    const rows=visible.filter(({item})=>item.revision && !text?.has(item.id))
      .slice(0,previewBatchSize).map(({item:{id,revision}})=>({id,revision}))
    if(!rows.length)return
    const controller=new AbortController()
    const {signal}=controller
    void request<Hit[]>('/library',{owner,type:'previews',rows},signal).then(batch=>{
      if(signal.aborted)return
      const next=new Map(text)
      for(const {id} of rows)next.set(id,'')
      for(const {id,excerpt} of batch)next.set(id,excerpt)
      setPreviews({entries,text:next})
      warn('')
    }).catch(err=>{if(!signal.aborted)warn(message(err))})
    return ()=>controller.abort()
  },[visible,entries,words,owner,text,setPreviews])
  const first=hits[0]?.hit
  useEffect(()=>{
    if(!ready || pendingOpen.current!==query) return
    pendingOpen.current=null
    if(first && !busy && document.activeElement===searchBox.current) open(first.id,first.quote)
  },[ready,query,first,busy,searchBox,open])
  const currentRow=useRef<HTMLDivElement>(null)
  const returning=useRef(!!currentId)
  useEffect(()=>{
    if(!ready || !returning.current)return
    returning.current=false
    if(document.activeElement!==searchBox.current)currentRow.current?.scrollIntoView({block:'nearest'})
  },[ready,searchBox])
  const selection=new Set(selected)
  const chosen=ready?hits.filter(({item})=>selection.has(item.id)).map(h=>h.item):[]
  const all=hits.length>0 && chosen.length===hits.length
  function chooseTag(value:string) {filterTag(value===tag?'':value);select([]);say('')}
  const toggle=(id:string)=>select(selection.has(id)?selected.filter(t=>t!==id):[...selected,id])
  const tagged=entries.filter(n=>n.tags?.some(t=>t.toLowerCase()===tag.toLowerCase()))
  const transfers=<>
    <button disabled={busy} onClick={()=>picker.current?.click()}><Upload/>导入 Markdown</button>
    <button title="导出正文、目录、标签和自测题，不含原图" disabled={busy || !ready || !hits.length} onClick={()=>void lib.exportFiles(chosen.length?chosen:hits.map(h=>h.item))}>
      <Download/>{chosen.length?'导出所选':'导出 Markdown'}</button>
  </>
  return <div className={c.library} data-simple={!!desk}>
    <div className={c.heading}>
      {desk?<div className={c.caption}>
        <h1>{folder||'我的笔记'}</h1><small>{ready?'共 '+hits.length+' 篇':'搜索中…'}</small>
      </div>:<h1>{folder||'全部笔记'}</h1>}
      <div>
        <input hidden type="file" multiple accept=".md,.markdown" ref={picker} aria-label="选择 Markdown 文件"
          onChange={e=>{void lib.importFiles(Array.from(e.target.files??[]),reset);e.target.value=''}}/>
        {desk?<button className={c.folderButton} title="笔记目录" aria-label="笔记目录" onClick={desk.directory}><Folder/><span>目录</span></button>:transfers}
        {showCreate && <button disabled={busy} className={c.primary} onClick={create}><Plus/>{desk?'新建':'新建笔记'}</button>}
        {desk && <More label="更多笔记操作">
          <button onClick={()=>{setManage(!manage);select([])}}>{manage?'退出批量管理':'批量管理'}</button>
          {!!lib.tags.length && <button onClick={()=>setTagsOpen(!tagsOpen)}><Tag/>{tagsOpen?'收起标签':'筛选标签'}</button>}
          {transfers}{desk.extras}
        </More>}
      </div>
    </div>
    {folder && <div className={c.folder}>
      <button onClick={reset}>查看全部笔记</button>
      {!studyFolders.includes(folder) && <button disabled={busy} onClick={drop}><Trash2/>移除目录</button>}
    </div>}
    <label className={c.search}><Search/>
      <input type="search" ref={searchBox} maxLength={160} placeholder={desk?'搜索笔记标题或正文':'搜索标题、正文、标签、代码和自测题'} aria-label="全文搜索"
        value={query} onChange={e=>{pendingOpen.current=null;search(e.target.value);setResults(undefined);select([]);say('');warn('')}}
        onKeyDown={e=>{
          if(e.key!=='Enter' || busy || e.nativeEvent.isComposing) return
          if(ready && first)open(first.id,first.quote)
          else if(!ready)pendingOpen.current=query
        }}/>
    </label>
    {(!desk || tagsOpen || tag) && !!lib.tags.length && <div className={c.filters}>
      <button aria-pressed={!tag} onClick={()=>chooseTag('')}>全部标签</button>
      {lib.tags.map(t=><button key={t} aria-pressed={tag===t} onClick={()=>chooseTag(t)}>#{t}</button>)}
    </div>}
    {tag && <div className={c.folder}>
      <span>「{tag}」共 {tagged.length} 篇</span>
      <button disabled={busy} onClick={()=>void lib.labels(tagged,'rename',tag)}>重命名标签</button>
      <button disabled={busy} onClick={()=>void lib.labels(tagged,'remove',tag)}>删除标签</button>
    </div>}
    {feedback && <Feedback lib={lib}/>}
    {error && <p role="alert">{error}</p>}
    {batch && <div className={c.batch}>
      <label><input type="checkbox" checked={all} disabled={!ready || !hits.length || busy} onChange={()=>select(all?[]:hits.map(h=>h.item.id))}/>
        {chosen.length?'已选 '+chosen.length:'全选'}</label>
      {chosen.length?<div>
        <button disabled={busy} onClick={()=>void lib.move(chosen)}><FolderInput/>移动</button>
        <button disabled={busy} onClick={()=>void lib.labels(chosen,'add')}>添加标签</button>
        <button disabled={busy} onClick={()=>void lib.labels(chosen,'remove')}>移除标签</button>
        <button disabled={busy} className={c.danger} onClick={()=>void lib.remove(chosen)}><Trash2/>删除所选</button>
        {!desk && <button onClick={()=>select([])}>取消选择</button>}
      </div>:<small>{ready?'共 '+hits.length+' 篇':error?'':'搜索正文中…'}</small>}
      {desk && <button onClick={()=>{setManage(false);select([])}}>完成</button>}
    </div>}
    {ready && !hits.length && <div className={c.empty}>{query || tag?'没有匹配的笔记':'还没有笔记，可以新建或导入 Markdown。'}
      {(query || tag) && <button onClick={()=>lib.clear()}>清除筛选</button>}</div>}
    {visible.map(({item,hit})=>{
      const excerpt=words.length?hit.excerpt:text?.get(item.id)
      return <div key={item.id} className={c.row} data-checked={selection.has(item.id)}
        ref={currentId===item.id?currentRow:undefined} data-current={currentId===item.id}>
        {batch && <label><input type="checkbox" checked={selection.has(item.id)} aria-label={'选择 '+(item.title||'未命名笔记')} disabled={busy || !ready} onChange={()=>toggle(item.id)}/></label>}
        <div className={c.body}>
          <button className={c.open} aria-current={currentId===item.id?'page':undefined} disabled={busy} onClick={()=>open(item.id,hit.quote)}>
            {item.cover &&
              /* eslint-disable-next-line @next/next/no-img-element -- authenticated private thumbnail */
              <img className={c.cover} src={thumbnailUrl(item.id,item.cover)} alt="" loading="lazy"/>}
            <b>{highlight(item.title||'未命名笔记',pattern)}<ArrowRight/></b>
            {excerpt && <p title={excerpt}>{highlight(excerpt,pattern)}</p>}
            {excerpt===undefined && !error && <span aria-hidden className={c.placeholder}/>}
          </button>
          <div className={c.tags}>
            {item.folder ? <button className={c.location} title={'查看目录 '+item.folder} onClick={()=>browse(item.folder)}><Folder/>{item.folder}</button> : <small>未分类</small>}
            <small className={c.date}>{date.format(new Date(item.updated))}</small>
            {item.tags?.map(t=><button key={t} onClick={()=>chooseTag(t)}>#{t}</button>)}
          </div>
        </div>
        {batch && <div className={c.commands}>
          <button aria-label="添加标签" title="添加标签" disabled={busy} onClick={()=>void lib.labels([item],'add')}><Tag/><span>标签</span></button>
          <button aria-label="删除笔记" title="删除笔记" className={c.danger} disabled={busy} onClick={()=>void lib.remove([item])}><Trash2/><span>删除</span></button>
        </div>}
      </div>
    })}
    {count<hits.length && <button ref={more} onClick={()=>setPage({scope,count:count+previewBatchSize})}>加载更多</button>}
  </div>
}

export function Feedback({lib}:{lib:LibraryState}) {
  return <div role="status" className={c.feedback}>{lib.feedback}<button title="关闭提示" onClick={()=>lib.say('')}><X/></button></div>
}
