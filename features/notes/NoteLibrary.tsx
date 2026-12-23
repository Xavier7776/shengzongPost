import { useEffect,useRef,useState } from 'react'
import { ArrowRight,Download,Folder,FolderInput,Plus,Search,Tag,Trash2,Upload,X } from 'lucide-react'
import { studyFolders } from './categories'
import { imageUrl,message,request } from './client'
import type { Entry } from './model'
import type { useLibrary } from './useLibrary'
import { keywords,type Hit } from './collection-model'
import c from './library.module.css'

export type LibraryState=ReturnType<typeof useLibrary>
type Props={currentId:string;showCreate:boolean;browse:(folder:string)=>void;lib:LibraryState;entries:Entry[];owner:number;folder:string;busy:boolean;open:(id:string,quote?:string)=>void
  create:()=>void;reset:()=>void;drop:()=>void}

function highlight(value:string,query:string) {
  const words=keywords(query)
  if(!words.length) return value
  const pattern=new RegExp('('+words.map(t=>t.replace(/[.*+?^${}()|[\]\\]/g,'\\$&')).join('|')+')','gi')
  return value.split(pattern).map((s,i)=>i%2?<mark key={i}>{s}</mark>:s)
}

export function Library({currentId,showCreate,browse,lib,entries,owner,folder,busy,open,create,reset,drop}:Props) {
  const {query,search,selected,select,tag,filterTag,searchBox,feedback,say}=lib
  const [results,set]=useState<{query:string;entries:Entry[];hits:Hit[]}>()
  const [error,warn]=useState('')
  const picker=useRef<HTMLInputElement>(null)
  const pendingOpen=useRef<string|null>(null)
  useEffect(()=>{
    const controller=new AbortController()
    const timer=setTimeout(()=>{
      void request<Hit[]>('/library',{owner,type:'search',query},controller.signal)
        .then(hits=>{if(!controller.signal.aborted){set({query,entries,hits});warn('')}})
        .catch(err=>{if(!controller.signal.aborted)warn(message(err))})
    },query?180:0)
    return ()=>{controller.abort();clearTimeout(timer)}
  },[owner,entries,query])
  const ready=results?.query===query && results.entries===entries
  const byId=new Map(entries.map(n=>[n.id,n]))
  const hits=ready?results.hits.flatMap(hit=>{
    const item=byId.get(hit.id)
    return item && (!folder || item.folder===folder) && (!tag || item.tags?.some(t=>t.toLowerCase()===tag.toLowerCase()))?[{item,hit}]:[]
  }):[]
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
  const chosen=hits.filter(({item})=>selection.has(item.id)).map(h=>h.item)
  const all=hits.length>0 && chosen.length===hits.length
  function chooseTag(value:string) {filterTag(value===tag?'':value);select([]);say('')}
  const toggle=(id:string)=>select(selection.has(id)?selected.filter(t=>t!==id):[...selected,id])
  const tagged=entries.filter(n=>n.tags?.some(t=>t.toLowerCase()===tag.toLowerCase()))
  return <div className={c.library}>
    <div className={c.heading}>
      <h1>{folder||'全部笔记'}</h1>
      <div>
        <input hidden type="file" multiple accept=".md,.markdown" ref={picker} aria-label="选择 Markdown 文件"
          onChange={e=>{void lib.importFiles(Array.from(e.target.files??[]),reset);e.target.value=''}}/>
        <button disabled={busy} onClick={()=>picker.current?.click()}><Upload/>导入 Markdown</button>
        <button title="导出正文、目录、标签和自测题，不含原图" disabled={busy || !hits.length} onClick={()=>void lib.exportFiles(chosen.length?chosen:hits.map(h=>h.item))}>
          <Download/>{chosen.length?'导出所选':'导出 Markdown'}</button>
        {showCreate && <button disabled={busy} className={c.primary} onClick={create}><Plus/>新建笔记</button>}
      </div>
    </div>
    {folder && <div className={c.folder}>
      <button onClick={reset}>查看全部笔记</button>
      {!studyFolders.includes(folder) && <button disabled={busy} onClick={drop}><Trash2/>移除目录</button>}
    </div>}
    <label className={c.search}><Search/>
      <input type="search" ref={searchBox} maxLength={160} placeholder="搜索标题、正文、标签、代码和自测题" aria-label="全文搜索"
        value={query} onChange={e=>{pendingOpen.current=null;search(e.target.value);select([]);say('');warn('')}}
        onKeyDown={e=>{
          if(e.key!=='Enter' || busy || e.nativeEvent.isComposing) return
          if(first)open(first.id,first.quote)
          else if(!ready)pendingOpen.current=query
        }}/>
    </label>
    {!!lib.tags.length && <div className={c.filters}>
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
    <div className={c.batch}>
      <label><input type="checkbox" checked={all} disabled={!hits.length || busy} onChange={()=>select(all?[]:hits.map(h=>h.item.id))}/>
        {chosen.length?'已选 '+chosen.length:'全选'}</label>
      {chosen.length?<div>
        <button disabled={busy} onClick={()=>void lib.move(chosen)}><FolderInput/>移动</button>
        <button disabled={busy} onClick={()=>void lib.labels(chosen,'add')}>添加标签</button>
        <button disabled={busy} onClick={()=>void lib.labels(chosen,'remove')}>移除标签</button>
        <button disabled={busy} className={c.danger} onClick={()=>void lib.remove(chosen)}><Trash2/>删除所选</button>
        <button onClick={()=>select([])}>取消选择</button>
      </div>:<small>{ready?'共 '+hits.length+' 篇':error?'':'搜索中…'}</small>}
    </div>
    {ready && !hits.length && <div className={c.empty}>{query || tag?'没有匹配的笔记':'还没有笔记，可以新建或导入 Markdown。'}
      {(query || tag) && <button onClick={()=>lib.clear()}>清除筛选</button>}</div>}
    {hits.map(({item,hit})=><div key={item.id} className={c.row} data-checked={selection.has(item.id)}
      ref={currentId===item.id?currentRow:undefined} data-current={currentId===item.id}>
      <label><input type="checkbox" checked={selection.has(item.id)} aria-label={'选择 '+(item.title||'未命名笔记')} disabled={busy} onChange={()=>toggle(item.id)}/></label>
      <div className={c.body}>
        <button className={c.open} aria-current={currentId===item.id?'page':undefined} disabled={busy} onClick={()=>open(item.id,hit.quote)}>
          {item.cover &&
            /* eslint-disable-next-line @next/next/no-img-element -- authenticated private thumbnail */
            <img className={c.cover} src={imageUrl(item.id,item.cover)} alt="" loading="lazy"/>}
          <b>{highlight(item.title||'未命名笔记',query)}<ArrowRight/></b>
          {hit.excerpt && <p title={hit.excerpt}>{highlight(hit.excerpt,query)}</p>}
        </button>
        <div className={c.tags}>
          {item.folder ? <button className={c.location} title={'查看目录 '+item.folder} onClick={()=>browse(item.folder)}><Folder/>{item.folder}</button> : <small>未分类</small>}
          <small className={c.date}>{new Date(item.updated).toLocaleDateString('zh-CN',{year:'numeric',month:'short',day:'numeric'})}</small>
          {item.tags?.map(t=><button key={t} onClick={()=>chooseTag(t)}>#{t}</button>)}
        </div>
      </div>
      <div className={c.commands}>
        <button aria-label="添加标签" title="添加标签" disabled={busy} onClick={()=>void lib.labels([item],'add')}><Tag/><span>标签</span></button>
        <button aria-label="删除笔记" title="删除笔记" className={c.danger} disabled={busy} onClick={()=>void lib.remove([item])}><Trash2/><span>删除</span></button>
      </div>
    </div>)}
  </div>
}

export function Feedback({lib}:{lib:LibraryState}) {
  return <div role="status" className={c.feedback}>{lib.feedback}<button title="关闭提示" onClick={()=>lib.say('')}><X/></button></div>
}
