'use client'

import { lazy, Suspense, useEffect, useEffectEvent, useMemo, useRef, useState } from 'react'
import { readNote } from '../desk/read'
import { cached, remember as cacheNote } from '../desk/cache'
import { canPrefetch } from '@/shared/prefetch'
import More from '../desk/More'
import type { NotesBridge } from '../desk/model'
import type { Editor } from '@tiptap/react'
import { Pencil, Mountain, ClipboardPenLine, ArrowLeft, Check, ChevronDown, ChevronsLeft, Clock3, Cloud, Download, FileText, Folder, MessageSquare, BookOpen, PanelRight, ArrowUpRight,
  Image as ImageIcon, ImagePlus, Maximize, Minimize, LoaderCircle, Network, Notebook, PanelLeft, Plus, ScanText, Search, Sparkles, Tag, Trash2, X } from 'lucide-react'
import { defense, defenseFolders, shortFolder, studyFolders, pendingFolder } from './categories'
import { formattedDraft, questionOffset, type arrange, type Layout } from './text-layout'
import { NoteDialog } from './NoteDialog'
import { useDecision } from './WorkspaceDialogs'
import type { RecoveryView } from './RecoveryDialog'
import { useLibrary } from './useLibrary'
import { Library,Feedback } from './NoteLibrary'
import Overview from './Overview'
import FocusTimer from '@/shared/ui/FocusTimer'
import type { Overview as Summary } from './insights'
import { CapturePanel, Versions } from './CapturePanel'
import { plain, type Pending, type Version } from './organize'
import { useMediaQuery } from '@/shared/browser-state'
import { blank, styles, type Entry, type Saved } from './model'
import { imageUrl, thumbnailUrl, message, request, useNotebook } from './client'
import { useCapture } from './useCapture'
import s from './notes.module.css'

const LazyReader=lazy(()=>import('./NoteReader'))
const LazyEditor=lazy(()=>import('./NoteEditor'))
const Graph=lazy(()=>import('./KnowledgeGraph'))
const Ask=lazy(()=>import('./Ask').then(m=>({default:m.Ask})))
const Related=lazy(()=>import('./LearningPanel').then(m=>({default:m.Related})))
const Review=lazy(()=>import('./LearningPanel').then(m=>({default:m.Review})))
const TextFormat=lazy(()=>import('./TextFormat').then(m=>({default:m.TextFormat})))
const Recovery=lazy(()=>import('./RecoveryDialog').then(m=>({default:m.Recovery})))

const date = new Intl.DateTimeFormat('zh-CN', { timeZone: 'Asia/Shanghai', year: 'numeric', month: 'long', day: 'numeric' })

export default function Notes({ desk, owner, entries, initial, aiAvailable, pending, overview:initialSummary, startHome=false }: {
  desk?: NotesBridge
  startHome?: boolean
  overview?: Summary
  pending: Pending[]
  owner: number; entries: Entry[]; initial: Saved | null; aiAvailable: boolean
}) {
  const decide=useDecision()
  const folderKey='study.emptyFolders.'+owner
  const [expanded,setExpanded]=useState(true)
  const [created,setCreated]=useState<string[]>(()=>{
    try {
      const saved=JSON.parse(localStorage.getItem(folderKey)??'[]')
      return Array.isArray(saved)?saved.filter(f=>typeof f==='string' && f.length<=60):[]
    } catch {return []}
  })
  function rememberFolders(list:string[]) {
    setCreated(list)
    try {localStorage.setItem(folderKey,JSON.stringify(list))} catch {warn('空目录仅在本次访问中保留。')}
  }
  const book = useNotebook(owner, entries, initial ?? blank())
  const { note, items, current, setItems, processing, error, status, flush, update, open } = book
  const [startLibrary]=useState(()=>desk ? true : new URLSearchParams(window.location.search).get('view')==='library')
  const [home,setHome] = useState(startHome || startLibrary)
  const previousRef=useRef<{entries:Entry[];version:string;data:Summary} | undefined>(undefined)
  const [firstOverview,setFirstOverview]=useState(startHome && !startLibrary ? initialSummary : undefined)
  const [activity,refreshHome] = useState(0)
  const [session, setSession] = useState(0)
  const [locked, setLocked] = useState(false)
  const narrow = useMediaQuery('(max-width: 960px)')
  const small = !!desk || narrow
  const [graph,setGraph] = useState(false)
  const graphButton=useRef<HTMLButtonElement>(null)
  async function openGraph() {
    if(busy)return
    closePanel()
    if(graph)return
    setLocked(true)
    try {
      await flush()
      setGraph(true)
    } catch(err) {warn(message(err))}
    finally {setLocked(false)}
  }
  function closeGraph() {
    setGraph(false)
    graphButton.current?.focus({preventScroll:true})
  }
  const [recovery,setRecovery]=useState<RecoveryView>()
  useEffect(()=>{
    try {sessionStorage.removeItem('study.restored.'+owner)} catch { /* session storage disabled */ }
  },[owner])
  async function openRecovery(view:RecoveryView) {
    if(busy)return
    try {
      await flush()
      closePanel()
      lib.say('')
      setRecovery(view)
    } catch(err){warn(message(err))}
  }
  const [linkVersion,refreshLinks] = useState(0)
  const [mode, setMode] = useState<'截图' | '关联' | '问答' | '复习'>('截图')
  const [asked,setAsked] = useState(false)
  function selectMode(tab:typeof mode) {
    if(tab==='问答') setAsked(true)
    setMode(tab)
  }
  const [source, locate] = useState<{ id:string; quote:string } | null>(null)
  const [panel, setPanel] = useState<'left' | 'right' | null>(null)
  const [foldLeft, setFoldLeft] = useState(!!desk)
  const [foldRight, setFoldRight] = useState(true)
  const toggleLeft = () => small ? setPanel(panel === 'left' ? null : 'left') : setFoldLeft(!foldLeft)
  const toggleRight = () => small ? setPanel(panel === 'right' ? null : 'right') : setFoldRight(!foldRight)
  const backToLibrary=useRef(false)
  const [highlighted,setHighlighted]=useState('')
  const focused = foldLeft && foldRight
  function toggleFocus() {
    setFoldLeft(!focused)
    setFoldRight(!focused)
  }

  const [filter, setFilter] = useState('')
  const [reading,setReading]=useState(()=>!!initial && defenseFolders.includes(initial.folder))
  const [preview, setPreview] = useState('')
  const dialog = useRef<HTMLDialogElement>(null)
  const picker = useRef<HTMLInputElement>(null)
  const title = useRef<HTMLTextAreaElement>(null)
  const appendedAt=useRef<number | null>(null)
  const [editor,setEditor] = useState<Editor | null>(null)
  const enterBody=useRef(false)
  useEffect(()=>{
    if(editor && enterBody.current) {
      enterBody.current=false
      if(document.activeElement===title.current) editor.commands.focus('start')
    }
  },[editor])
  useEffect(() => {
    if (reading || !source || !editor || editor.isDestroyed || note.id !== source.id) return
    const frame = requestAnimationFrame(() => {
      if (editor.isDestroyed) return
      const quote = source.quote.split('\n').sort((a,b) => b.length-a.length)[0].trim()
      const block = Array.from(editor.view.dom.querySelectorAll('p,h2,pre')).find(n => n.textContent?.includes(quote))
      if (block) {
        block.scrollIntoView({block:'center'})
        // Animate outside the document schema so ProseMirror does not reconcile a DOM mutation.
        block.animate([{ outline:'3px solid #8aa897', outlineOffset:'4px' },
          { outline:'3px solid #8aa897', outlineOffset:'4px', offset:0.8 },
          { outline:'3px solid transparent', outlineOffset:'4px' }],4500)
        locate(null)
      }
    })
    return () => cancelAnimationFrame(frame)
  },[editor,source,note.id,reading])
  function show(next: Saved) {
    setEditor(null)
    enterBody.current=false
    setReading(!!next.id && defenseFolders.includes(next.folder))
    open(next)
    setSession(i => i + 1)
  }
  const counts=useMemo(()=>{
    const result=new Map<string,number>()
    for(const item of items) if(item.folder) result.set(item.folder,(result.get(item.folder)??0)+1)
    return result
  },[items])
  const folders=useMemo(()=>Array.from(new Set([...studyFolders,...created,...counts.keys()])),[created,counts])
  const characterCount=useMemo(()=>home || reading ? 0 : plain(note.body).replace(/\s/g,'').length,[home,reading,note.body])
  const defenseCount=defenseFolders.reduce((sum,name)=>sum+(counts.get(name)??0),0)
  const lib=useLibrary(owner,book,folders,startLibrary,(entries,affected)=>{
    const active=current.current
    setItems(entries)
    if(affected.some(row=>row.id===active.id)) {
      const saved=entries.find(n=>n.id===active.id)
      if(!saved) {
        show(blank())
        if(!home) {setHome(true);lib.show(true);lib.clear();closePanel()}
      } else open({...active,revision:saved.revision!,folder:saved.folder})
    }
    refreshLinks(n=>n+1)
    refreshHome(n=>n+1)
  })
  const [formatSource,setFormatSource]=useState<string>()
  function openFormat(text='') {
    closePanel()
    setFormatSource(text)
  }
  const embedded = !!desk
  const active = desk?.active ?? true
  const capture = useCapture(owner, aiAvailable, book, editor, locked || lib.working || formatSource!==undefined, pending, show, ()=>assistant('截图'), active)
  const { style, setStyle, auto, setAuto, progress, warning, warn, receive, enqueue, drag } = capture
  const busy = capture.waiting > 0 || capture.writing || locked || lib.working
  async function restore(version?: Version) {
    setLocked(true)
    try {
      await flush()
      const n = current.current
      const result = await request<{ revision:number;updated:string;tags:string[] }>('/inbox', {
        owner, type: version?'restore':'restoreImages', target: n.id, revision: n.revision, version: version?.revision,
      })
      const restored=await request<Saved>('?id='+n.id)
      show(restored)
      setItems(list => [{id:n.id,title:restored.title,folder:restored.folder,cover:restored.images[0],revision:restored.revision,tags:result.tags,updated:result.updated}, ...list.filter(item => item.id !== n.id)])
      lib.say(version?'已恢复版本 '+version.revision+'，原始截图已保留。':'已找回移除的原图，正文未改变。')
    } catch (err) { warn(message(err)) }
    finally { setLocked(false) }
  }
  useEffect(()=>{
    if(!editor || editor.isDestroyed || appendedAt.current===null)return
    const frame=requestAnimationFrame(()=>{
      if(editor.isDestroyed || appendedAt.current===null)return
      editor.view.dom.children[appendedAt.current]?.scrollIntoView({block:'center'})
      appendedAt.current=null
    })
    return ()=>cancelAnimationFrame(frame)
  },[editor])

  async function saveFormat(layout:Layout,formatted:ReturnType<typeof arrange>,append:boolean) {
    setLocked(true)
    processing.current++
    try {
      await flush()
      const base=append?current.current:blank()
      const id=base.id||crypto.randomUUID()
      const draft=formattedDraft(layout,formatted,base,append)
      const row=await request<{revision:number;updated:string}>('',{owner,id,revision:base.revision,type:'save',draft})
      show({...base,...draft,id,revision:row.revision})
      setReading(false)
      setItems(list=>[{id,title:draft.title,folder:draft.folder,cover:base.images[0],tags:list.find(n=>n.id===id)?.tags,
        revision:row.revision,updated:row.updated},...list.filter(n=>n.id!==id)])
      setGraph(false)
      if(home)backToLibrary.current=lib.active
      lib.show(false)
      setHome(false)
      setHighlighted(id)
      setFormatSource(undefined)
      lib.say(append?'已追加到笔记末尾':'已保存排版后的笔记')
      if(append)appendedAt.current=base.body.content?.length??0
    } finally {processing.current--;setLocked(false)}
  }
  const pasteText=useEffectEvent((e:ClipboardEvent)=>{
    if(busy || e.defaultPrevented || document.querySelector('dialog[open]') || e.clipboardData?.files.length ||
      (e.target instanceof Element && e.target.closest('input,textarea,select,[contenteditable],[role="textbox"]')))return
    const text=e.clipboardData?.getData('text/plain')
    if(text?.trim()) {e.preventDefault();openFormat(text)}
  })
  const openSearch=useEffectEvent(()=>{void browse('',true)})
  const save = useEffectEvent(() => { void flush().catch(() => {}) })
  useEffect(() => {
    if (!active) return
    function shortcut(event: KeyboardEvent) {
      const slash=event.key==='/' && !event.ctrlKey && !event.metaKey && !event.altKey &&
        !(event.target instanceof Element && event.target.closest('input,textarea,select,[contenteditable]'))
      const find=!embedded && (event.ctrlKey || event.metaKey) && event.key.toLowerCase()==='k'
      if ((slash || find) && !document.querySelector('dialog[open]')) {
        event.preventDefault()
        openSearch()
      }
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') { event.preventDefault(); save() }
    }
    const paste=(e:ClipboardEvent)=>pasteText(e)
    window.addEventListener('paste',paste)
    window.addEventListener('keydown', shortcut)
    return () => {
      window.removeEventListener('keydown', shortcut)
      window.removeEventListener('paste',paste)
    }
  }, [active, embedded])

  // A refreshed directory may arrive after selecting an item from the cache.
  // Never change the document beneath a writer or an open editor.
  const [NoteEditor, prepareEditor] = useState<typeof import('./NoteEditor').default | typeof LazyEditor>(() => LazyEditor)
  const [NoteReader, prepareReader] = useState<typeof import('./NoteReader').default | typeof LazyReader>(() => LazyReader)
  const [directory, setDirectory] = useState(entries)
  if (desk && directory !== entries) {
    setDirectory(entries)
    if (!locked && (status === '已保存' || status === '新笔记')) {
      setItems(previous => {
        const newer = new Map(previous.map(row => [row.id, row]))
        return entries.map(row => {
          const local = newer.get(row.id)
          return local && (local.revision ?? 0) > (row.revision ?? 0) ? local : row
        })
      })
      if (lib.active && initial && initial.id === note.id && initial.revision > note.revision) show(initial)
    }
  }
  useEffect(() => {
    if (!embedded || !home || !canPrefetch()) return
    let active = true
    void import('./NoteEditor').then(m => { if (active) prepareEditor(() => m.default) }).catch(() => {})
    void import('./NoteReader').then(m => { if (active) prepareReader(() => m.default) }).catch(() => {})
    return () => { active = false }
  }, [embedded, home])

  function jump(id:string, quote?:string) {
    locate(quote ? { id,quote } : null)
    if (id === note.id && (!desk || items.find(item => item.id === id)?.revision === note.revision)) {
      if(defenseFolders.includes(note.folder))setReading(true)
      setGraph(false)
      setHighlighted(id)
      if(lib.active)backToLibrary.current=true
      lib.show(false)
      lib.say('')
      setHome(false)
      closePanel()
    }
    else void change(id)
  }
  async function browse(folder='',focus=false,restore=false,tag='') {
    if(busy) return
    try {
      await flush()
      setGraph(false)
      if(!restore) {setHighlighted('');lib.clear();lib.filterTag(tag)}
      setFilter(folder)
      if(defenseFolders.includes(folder))setExpanded(true)
      setHome(true)
      lib.show(true)
      closePanel()
      if(focus) requestAnimationFrame(()=>lib.searchBox.current?.focus())
    } catch(err) {warn(message(err))}
  }
  async function drop(folder:string) {
    const list=items.filter(i=>i.folder===folder)
    if(list.length && !await lib.removeFolder(folder,list)) return
    rememberFolders(created.filter(f=>f!==folder))
    if(filter===folder)setFilter('')
  }
  async function overview() {
    if (busy) return
    try {await flush();setGraph(false);setHome(true);lib.show(false);lib.clear();closePanel();setFilter('')}
    catch (err) {warn(message(err))}
  }
  function assistant(tab:'问答'|'复习'|'截图') {
    selectMode(tab)
    setFoldRight(false)
    if (small) setPanel('right')
  }

  async function change(id?: string, deleting = false) {
    if (locked || processing.current) return
    if (deleting && !await decide({title:'移入回收站？',detail:'当前笔记和截图可以从回收站恢复。',action:'移入回收站'})) return
    setLocked(true)
    setHighlighted(id ?? '')
    if(id) {
      const target=items.find(item=>item.id===id)
      // Fetch the selected view in parallel with the document.
      void (target && defenseFolders.includes(target.folder)?import('./NoteReader'):import('./NoteEditor')).catch(()=>{})
    }
    warn('')
    try {
      await flush()
      if (deleting) {
        const n = current.current
        if (n.revision) await request('', { owner, type: 'delete', id: n.id, revision: n.revision })
        setItems(list => list.filter(i => i.id !== n.id))
        setFilter('')
      }
      const local = id && desk ? await cached<Saved>(owner, 'note:' + id) : undefined
      const hit = local && local.id === id && local.revision === items.find(row => row.id === id)?.revision
      const next = !id ? { ...blank(), folder: deleting ? '' : filter }
        : hit ? local : desk ? await readNote(owner, id) : await request<Saved>('?id=' + id)
      if (!next) throw Error('找不到笔记，请刷新目录。')
      if (desk && id && !hit) void cacheNote(owner, 'note:' + id, next)
      if (hit && id && navigator.onLine) {
        void readNote(owner, id, local.revision).then(fresh => {
          if (!fresh || fresh.revision <= local.revision) return
          void cacheNote(owner, 'note:' + id, fresh)
          setItems(rows => rows.map(row => row.id === id && row.revision === local.revision
            ? { ...row, title: fresh.title, folder: fresh.folder, revision: fresh.revision } : row))
          if (current.current === local) warn('其他设备更新了这篇笔记，重新打开可查看新版。')
        }).catch(err => { if (current.current === local) warn(message(err)) })
      }
      show(next)
      setGraph(false)
      backToLibrary.current=lib.active
      lib.show(false)
      lib.say('')
      setHome(false)
      setPanel(null)
      if (!id) {
        requestAnimationFrame(() => title.current?.focus())
      }
    } catch (err) {
      setHighlighted(highlighted)
      warn(message(err))
    } finally { setLocked(false) }
  }

  async function detach() {
    if (busy || !preview || !await decide({title:'移除原始截图？',detail:'已整理的文字和自测题会保留。需要时可通过历史版本恢复原图。',action:'移除原图',danger:true})) return
    dialog.current?.close()
    setLocked(true)
    try {
      await flush()
      const result=await request<{revision:number;updated:string}>('', {type:'detach',owner,id:note.id,imageId:preview,revision:current.current.revision})
      open({...current.current,revision:result.revision,images:current.current.images.filter(id=>id!==preview)})
      setItems(list=>list.map(n=>n.id===note.id?{...n,...result,cover:current.current.images[0]}:n))
    } catch (err) { warn(message(err)) }
    finally { setLocked(false) }
  }
  function analyze(mode: 'ai' | 'ocr') {
    dialog.current?.close()
    void enqueue([{ imageId: preview, mode }])
  }
  function pick() { if (!locked) picker.current?.click() }
  async function folderDialog(move=false) {
    const folder=await decide({ title:move?'新建目录并移动笔记':'新建目录', folders,
      current:move?note.folder:undefined, action:move?'创建并移动':'创建目录' })
    if(folder===null) return
    if(folder && !folders.includes(folder)) rememberFolders([folder,...created])
    if(move) {
      setFilter('')
      if(folder!==note.folder) update({folder})
    } else {
      await browse(folder)
    }
  }
  const [view,setView]=useState<'知识总结'|'薄弱点'|'学习路径'>('知识总结')

  const entry=items.find(i=>i.id===note.id)
  const updated=entry?.updated
  const left = small ? panel === 'left' : !foldLeft
  const right = small ? panel === 'right' : !foldRight
  const closePanel = () => setPanel(null)
  const disabled = small && !!panel
  const learning = { owner, book, available:aiAvailable, busy, jump, onActivity:()=>{refreshHome(v=>v+1)} }
  const target=desk?.target
  const report=desk?.setEntries
  useEffect(()=>{ report?.(items) },[items,report])
  const handled=useRef<typeof target>(undefined)
  const navigate=useEffectEvent(async()=>{
    if(!target || handled.current===target || busy || !active)return
    handled.current=target
    if(target.id)jump(target.id)
    else {
      closePanel()
      setFoldRight(true)
      if(home && !lib.active)await browse()
    }
  })
  useEffect(()=>{
    if(!target || !active || busy)return
    const frame=requestAnimationFrame(()=>void navigate())
    return ()=>cancelAnimationFrame(frame)
  },[target,active,busy])
  async function toBank(index?:number) {
    if(!desk || busy)return
    try {
      await flush()
      desk.add(current.current,plain(current.current.body),index)
    } catch(err) {warn(message(err))}
  }
  function leave(event: React.MouseEvent<HTMLAnchorElement>) {
    if (processing.current) { event.preventDefault(); warn('请等待截图处理完成再离开。') }
    else if (status === '未保存' || status === '待保存' || status === '保存中…') {
      event.preventDefault()
      const destination=event.currentTarget.href
      void flush().then(() => window.location.assign(destination)).catch(() => {})
    }
  }
  const notice = <>
    {progress && <div role="status" className={s.progress}><LoaderCircle className="animate-spin" />{progress}{capture.waiting > 1 && ' 还剩 ' + (capture.waiting - 1) + ' 张'}</div>}
    {warning && <p role="alert" className={s.error}>{warning} <button onClick={() => warn('')}>知道了</button></p>}
  </>
  const Root=desk?'div':'main'
  return <Root data-embedded={embedded} className={s.root} data-left={left} data-right={right} data-drag={drag}
    onKeyDown={event => {
      if(event.key!=='Escape' || event.nativeEvent.isComposing || event.defaultPrevented || document.querySelector('dialog[open]')) return
      if(event.target instanceof HTMLSelectElement && (!CSS.supports('selector(:open)') || event.target.matches(':open'))) return
      if(event.target===lib.searchBox.current && lib.query) return
      if(small && panel) closePanel()
      else if(graph) closeGraph()
      else if(!small) setFoldRight(true)
    }}>
    {disabled && <button autoFocus className={s.backdrop} aria-label="关闭侧栏" onClick={closePanel} />}
    <aside className={s.side} aria-label="笔记目录">
      <header>{desk?<strong>笔记目录</strong>:<button className={s.brand} disabled={busy} onClick={()=>void overview()} aria-label="知屿，返回学习主页"><Mountain/>知屿</button>}
        <button title="收起目录" onClick={toggleLeft}><ChevronsLeft /></button></header>
      {!desk && <>
        <button className={s.primary} disabled={busy} onClick={() => void change()} title={filter?'新建到「'+filter+'」':'新建笔记'}><Plus />新建笔记</button>
        <button className={s.search} onClick={()=>void browse('',true)} disabled={busy}><Search />全文搜索<kbd>/</kbd></button>
      </>}
      <div className={s.index}>
        {!desk && <>
          <button disabled={busy} aria-current={!graph && home && !lib.active} onClick={()=>void overview()}><BookOpen/>学习主页</button>
          <button onClick={()=>assistant('截图')}><ImagePlus/>截图整理{capture.pending.length>0 && <small>{capture.pending.length}</small>}</button>
          <button disabled={busy} onClick={()=>openFormat()}><ClipboardPenLine/>AI 文字排版</button>
          <button onClick={()=>assistant('问答')}><MessageSquare/>AI 问答</button>
          <button ref={graphButton} disabled={busy} aria-current={graph} onClick={()=>void openGraph()}><Network/>知识图谱</button>
        </>}
        <h2>目录<button title="新建目录" aria-label="新建目录" disabled={busy} onClick={()=>void folderDialog()}><Plus /></button></h2>
        <button disabled={busy} aria-current={!graph && lib.active && !filter} onClick={()=>void browse()}><Notebook />全部笔记<small>{items.length}</small></button>
        {studyFolders.filter(f=>!defenseFolders.includes(f) && f!==pendingFolder).map(categoryButton)}
        <button className={s.branch} aria-expanded={expanded} onClick={()=>setExpanded(v=>!v)}>
          <ChevronDown/><span>{defense}</span>{defenseCount>0 && <small>{defenseCount}</small>}
        </button>
        {expanded && defenseFolders.map(categoryButton)}
        {categoryButton(pendingFolder)}
        {folders.filter(f=>!studyFolders.includes(f)).map(folder => <div className={s.navRow} key={folder} data-current={!graph && lib.active && filter===folder}>
          <button disabled={busy} onClick={()=>void browse(folder)} title={folder}><Folder /><span>{folder}</span><small>{counts.get(folder)??0}</small></button>
          <button disabled={busy} className={s.delete} title={'移除目录 '+folder} onClick={()=>void drop(folder)}><Trash2/></button>
        </div>)}
        {!desk && <>
          <h2>最近编辑</h2>
          {items.slice(0,20).map(item => <div key={item.id} className={s.navRow} data-current={!graph && !home && item.id===note.id}>
            <button disabled={busy} aria-current={!graph && !home && item.id===note.id?'page':undefined} onClick={()=>jump(item.id)}><FileText/><span>{item.title||'未命名笔记'}</span></button>
            <button disabled={busy} className={s.delete} title={'删除 '+(item.title||'未命名笔记')} onClick={()=>void lib.remove([item])}><Trash2/></button>
          </div>)}
          {!items.length && <p>还没有笔记</p>}
        </>}
      </div>
      {!desk && <div className={s.safety}>
        <button disabled={busy} onClick={()=>void openRecovery('回收站')}><Trash2/>回收站</button>
        <button disabled={busy} onClick={()=>void openRecovery('完整备份')}><Download/>完整备份</button>
      </div>}
      {!desk && <div className={s.exits}>
        {owner>0 && <a className={s.back} href="/study" onClick={leave}>工作台首页<ArrowUpRight /></a>}
        {/* eslint-disable-next-line @next/next/no-html-link-for-pages -- direct visits run outside the blog router */}
        <a className={s.back} href="/" onClick={leave}>博客首页<ArrowUpRight /></a>
      </div>}
    </aside>
    <article className={s.paper} data-graph={graph} inert={locked || disabled || capture.writing || lib.working}>
      {graph && <Suspense fallback={null}><Graph key={items.length} activity={activity} owner={owner} entries={items} active={note.revision ? note.id : ''} jump={jump}
        toggleLeft={toggleLeft} toggleRight={toggleRight} close={closeGraph} onLinksChanged={()=>refreshLinks(n=>n+1)}/></Suspense>}
      {!(desk && home) && <div className={s.meta} data-list={lib.active}>
        {!desk && <button className={s.openLeft} title="笔记目录" onClick={toggleLeft}><PanelLeft /></button>}
        {(!home || (!desk && lib.active)) && <button title={!home && (desk || backToLibrary.current)?'返回笔记列表':'返回学习主页'} className={s.returnHome} disabled={busy}
          onClick={()=>void (!home && (desk || backToLibrary.current)?browse(filter,false,true):overview())}><ArrowLeft/></button>}
        {home ? <>
          <b>{lib.active?'笔记管理':'学习主页'}</b>
          {small && lib.active && <div className={s.recoverNav}>
            <button disabled={busy} onClick={()=>void openRecovery('回收站')}>回收站</button>
            <button disabled={busy} onClick={()=>void openRecovery('完整备份')}>完整备份</button>
          </div>}
          <span className={s.identity} title={owner<0?'访客笔记保存在独立空间。清除浏览器 Cookie 后无法找回。':'私人空间'}>
            {owner<0?'访客空间 · 仅此浏览器':'私人空间'}</span>
          {!desk && !lib.active && <FocusTimer compact/>}
          {!small && !lib.active && <button className={s.newMobile} disabled={busy} onClick={()=>void browse()}><Notebook/>笔记管理</button>}
          {small && !lib.active && <button className={s.newMobile} disabled={busy} onClick={()=>void change()}><Plus/>新建笔记</button>}
        </> : <>
        <button className={s.moveFolder} aria-label="移动到目录" title="移动到目录" disabled={busy} onClick={()=>void folderDialog(true)}><Folder /><span>{note.folder || '未分类'}</span><ChevronDown /></button>

        {!reading && <>{!desk && <><i>/</i><strong>{note.title || '新笔记'}</strong></>}
        <button className={s.state} onClick={saveClick} title="保存笔记 (Ctrl+S)" aria-live="polite">
          {status === '保存中…' ? <LoaderCircle className="animate-spin" /> : status === '已保存' ? <Check /> : <Cloud />}{status}</button></>}
        <button className={s.readToggle} disabled={busy} onClick={()=>{locate(null); setReading(!reading)}}>
          {reading?<><Pencil/>编辑</>:<><BookOpen/>阅读</>}
        </button>
        {!desk && <button className={s.focus} title={focused ? '退出专注模式' : '专注模式'} aria-pressed={focused} onClick={toggleFocus}>
          {focused ? <Minimize /> : <Maximize />}
        </button>}
        {!desk && !small && (!left || !right) && <FocusTimer compact/>}
        <Versions note={note} busy={busy} restore={restore} flush={flush}/>

        </>}
        {desk?<More label="更多笔记操作">
          <button onClick={toggleRight}><PanelRight/>笔记助手</button>
          <button disabled={busy} onClick={()=>openFormat()}><ClipboardPenLine/>文字排版</button>
          {entry && <>
            <button disabled={busy} onClick={()=>void lib.labels([entry],'add')}><Tag/>添加标签</button>
            <button disabled={busy} onClick={()=>void lib.exportFiles([entry])}><Download/>导出 Markdown</button>
          </>}
          {note.id?<button data-danger disabled={busy} onClick={()=>void (entry?lib.remove([entry]):change(undefined,true))}><Trash2/>删除笔记</button>:
            <button disabled={busy} onClick={()=>void browse(filter)}><X/>取消新建</button>}
        </More>:<button className={s.openRight} title="AI 助手" onClick={toggleRight}><PanelRight/>{!small && (home || reading) && "AI 助手"}</button>}
      </div>}
      {lib.active && <div className={s.scroll}>
        {!right && notice}
        <Library desk={desk?{directory:toggleLeft,extras:<>
          <button disabled={busy} onClick={()=>void openRecovery('回收站')}><Trash2/>回收站</button>
          <button disabled={busy} onClick={()=>void openRecovery('完整备份')}><Download/>完整备份</button>
          <button onClick={toggleRight}><PanelRight/>笔记助手</button>
        </>}:undefined} currentId={highlighted} showCreate={small || !left} browse={folder=>void browse(folder)} lib={lib} entries={items} owner={owner} folder={filter} open={jump} busy={busy}
          reset={()=>{setFilter('');lib.clear()}} create={()=>void change()} drop={()=>void drop(filter)}/>
      </div>}
      {!desk && home && !lib.active && <div className={s.scroll} data-overview="">
        {lib.feedback && <Feedback lib={lib}/>}
        {!right && notice}
        <Overview previousRef={previousRef} initial={firstOverview} consume={setFirstOverview} entries={items} browse={()=>void browse()} view={view} setView={setView} owner={owner} ai={aiAvailable} count={items.length} version={[activity,linkVersion,items[0]?.updated,items.length].join('/')}
          busy={busy} jump={jump} review={()=>assistant('复习')} create={()=>void change()} upload={pick}
          shortcuts={small && <>
            <button onClick={()=>void browse()}><Notebook/>全部笔记</button>
            <button onClick={()=>assistant('截图')}><ImagePlus/>截图</button>
            <button disabled={busy} onClick={()=>openFormat()}><ClipboardPenLine/>文字排版</button>
            <button disabled={busy} onClick={()=>void openGraph()}><Network/>知识图谱</button>
            <button onClick={()=>assistant('问答')}><MessageSquare/>AI 问答</button>
          </>}/>
      </div>}
      <div hidden={home} className={s.scroll} key={session} data-reading={!!highlighted && highlighted===note.id}>
        {desk && !home && note.id && desk.linked(note.id).map(q=><button key={q.id} className={s.linkedQuestion}
          onClick={()=>desk.go('bank',{id:q.id})}><Notebook/>关联题目 · <span>{q.q||'图片题'}</span><ArrowUpRight/></button>)}
        {reading && !home && <>
          {error && <p className={s.error} role="alert">{error} <button onClick={saveClick}>重试保存</button></p>}
          {!right && notice}
          <Suspense fallback={<p role="status">正在排版…</p>}><NoteReader key={note.id} note={note} quote={source?.id===note.id?source.quote:undefined}
            preview={id=>{setPreview(id); dialog.current?.showModal()}} review={()=>assistant('复习')}/></Suspense>
        </>}
        <div className={s.content} hidden={reading}>
          {error && <p className={s.error} role="alert">{error} <button onClick={saveClick}>重试保存</button></p>}
          <textarea rows={1} ref={title} className={s.title} value={note.title} onChange={e => update({ title: e.target.value.replace(/[\r\n]+/g, ' ') })} maxLength={120}
            placeholder="未命名笔记" aria-label="笔记标题" onKeyDown={e => { if (e.key === 'Enter' && !e.nativeEvent.isComposing) { e.preventDefault()
              if(editor) editor.commands.focus('start')
              else enterBody.current=true
            } }} />

          {!!entry?.tags?.length && <div className={s.noteTags}>
            {entry.tags.map(t=><div key={t}>
              <button disabled={busy} onClick={()=>void browse('',false,false,t)}>#{t}</button>
              <button disabled={busy} aria-label={'移除标签 '+t} onClick={()=>void lib.labels([entry],'remove',t)}><X/></button>
            </div>)}
          </div>}
          <div className={s.noteActions}>
            <div className={s.info}><Clock3 />{updated ? date.format(new Date(updated)) : '尚未保存'}<i>·</i>{characterCount} 字</div>
            {desk?<button disabled={busy || !note.id} onClick={()=>void toBank()}><Notebook/>转为题目</button>:<>
            <button onClick={()=>void browse()} disabled={busy} title="全部笔记" aria-label="全部笔记"><Notebook/><span>全部笔记</span></button>
            <button disabled={busy} onClick={()=>openFormat()}><ClipboardPenLine/>文字排版</button>
            {entry && <>
              <button disabled={busy} onClick={()=>void lib.labels([entry],'add')}><Tag/>添加标签</button>
              <button aria-label="导出 Markdown" title="导出正文、目录、标签和自测题，不含原图" disabled={busy} onClick={()=>void lib.exportFiles([entry])}><Download/>导出<span>Markdown</span></button>
            </>}
            {note.id?<button className={s.delete} disabled={busy} onClick={()=>void (entry?lib.remove([entry]):change(undefined,true))}><Trash2/>删除笔记</button>:
              <button className={s.delete} disabled={busy} onClick={()=>void browse(filter)}><X/>取消新建</button>}
            </>}
          </div>
          {lib.feedback && <Feedback lib={lib}/>}
          {/* Keep undo history and in-flight image analysis alive until the note changes. */}
          {((!home && !reading) || preview || editor) && <Suspense fallback={<p role="status">正在加载编辑器…</p>}><NoteEditor body={note.body} update={update} ready={setEditor}
            pick={narrow ? () => { setMode('截图'); toggleRight() } : pick}>
            {!right && notice}
            {!right && !busy && (capture.receipts.length > 0 || capture.pending.length > 0) &&
              <button className={s.hint} onClick={() => {setMode('截图'); toggleRight()}}>查看整理结果{capture.pending.length > 0 && ' · ' + capture.pending.length + ' 张待确认'}</button>}
          </NoteEditor></Suspense>}
          {note.quiz.length > 0 && <details className={s.quiz}>
            <summary><BookOpen/>自测<small>{note.quiz.length} 题</small><ChevronDown/></summary>
            {note.quiz.map((q, i) => <details key={i}><summary>{i + 1}. {q.question}</summary><p>{q.answer}</p>
              {desk && <button className={s.linkedQuestion} disabled={busy || !note.id} onClick={()=>void toBank(i)}>
                <Notebook/>将第 {i+1} 题加入题库
              </button>}
            </details>)}
          </details>}
        </div>
      </div>
    </article>
    <input hidden ref={picker} type="file" multiple accept="image/png,image/jpeg,image/webp" aria-label="选择截图"
      onChange={e => { receive(Array.from(e.target.files ?? [])); e.target.value = '' }} />
    <aside className={s.assistant} aria-label="AI 助手">
      <header><strong>AI 助手</strong><button title="收起 AI 助手" onClick={toggleRight}><X /></button></header>
      <nav className={s.tabs} aria-label="笔记助手功能">
        {(['截图','关联','问答','复习'] as const).map(tab =>
          <button key={tab} aria-pressed={mode === tab} onClick={() => selectMode(tab)}>{tab}
            {tab === '截图' && (capture.waiting > 0 || capture.pending.length > 0) && <i/>}
          </button>)}
      </nav>
      <div className={s.inside}>
        {right && mode !== '截图' && notice}
        {asked && <div className={s.learning} hidden={mode !== '问答'}><Suspense fallback={null}><Ask {...learning}/></Suspense></div>}
        {mode === '关联' && <div className={s.learning}><Suspense fallback={null}><Related key={note.id+linkVersion} {...learning}/></Suspense></div>}
        {mode === '复习' && <div className={s.learning}><Suspense fallback={null}><Review key={note.id} {...learning}/></Suspense></div>}
        {mode === '截图' && <>
        <button className={s.drop} aria-label="上传截图" onClick={pick} disabled={locked}>
          <ImagePlus aria-hidden="true" className={s.photos} />{small ? '点击上传截图' : drag ? '松开添加截图' : '粘贴或拖入截图'}
          {!small && <span><kbd>Ctrl</kbd> + <kbd>V</kbd></span>}
        </button>
        <button className={s.toggle} role="switch" aria-checked={auto} disabled={!aiAvailable || busy} onClick={() => setAuto(!auto)}>
          自动分析<span /></button>
        {auto && <label className={s.mode}>保存到<select aria-label="保存到" value={capture.pinned ? 'current' : 'auto'}
          disabled={busy} onChange={e => capture.setPinned(e.target.value === 'current')}>
          <option value="auto">智能归档</option><option value="current">当前笔记</option>
        </select><ChevronDown /></label>}
        <label className={s.mode}>分析模式<select aria-label="分析模式" value={style} disabled={busy} onChange={e => setStyle(styles[e.target.selectedIndex])}>
          {styles.map(item => <option key={item}>{item}</option>)}
        </select><ChevronDown /></label>
        <p className={s.hint}>{auto ? capture.pinned ? 'DeepSeek V4.1 Flash 会收到截图和当前笔记片段。' : 'DeepSeek V4.1 Flash 会收到截图、候选标题及笔记片段。' : aiAvailable ? '仅保存原图，可手动分析' : '未配置 AI，可在原图中提取文字'}</p>
        {auto && !capture.pinned && <p className={s.routing}>
          自动归入对应学习目录。无法判断时放入
          <button disabled={busy} onClick={()=>void browse(pendingFolder)}>待定</button>。
        </p>}
        {right && notice}
        <CapturePanel entries={items} busy={busy} capture={capture} jump={jump} />
        {home && note.id && <button className={s.origin} disabled={busy} onClick={()=>jump(note.id)}><FileText/><span>{note.title||'未命名笔记'}</span></button>}
        <h2>原始截图 <span>{note.images.length}</span></h2>
        {right && note.images.map(imageId => <button key={imageId} className={s.thumb} onClick={() => { setPreview(imageId); dialog.current?.showModal() }}>
          {/* eslint-disable-next-line @next/next/no-img-element -- authenticated private original */}
          <img src={thumbnailUrl(note.id, imageId)} loading="lazy" alt={'查看原图 ' + imageId.slice(0, 4).toUpperCase()} />
          <small><ImageIcon />图 {imageId.slice(0, 4).toUpperCase()}</small>
        </button>)}
        {!note.images.length && <p className={s.hint}>{auto && !capture.pinned ? '原图会保存在归档后的笔记中。' : '原图会随当前笔记一起保存。'}</p>}
        </>}
      </div>
    </aside>
    {formatSource!==undefined && <Suspense fallback={null}><TextFormat initial={formatSource} offset={questionOffset(note.body)} owner={owner} ai={aiAvailable} folders={folders}
      defaultFolder={lib.active?filter:!home && !note.id?note.folder:''} currentTitle={!home && note.id?note.title:undefined}
      close={()=>setFormatSource(undefined)} save={saveFormat}/></Suspense>}
    {recovery && <Suspense fallback={null}><Recovery owner={owner} folders={created} initial={recovery} close={()=>setRecovery(undefined)}
      sync={entries=>{
        setItems(entries)
        lib.clear()
        setFilter('')
        refreshLinks(v=>v+1)
        refreshHome(v=>v+1)
      }}/></Suspense>}
    <NoteDialog ref={dialog} className={s.modal} onClose={() => setPreview('')}>
      {preview && <>
        <header>原图 {preview.slice(0, 4).toUpperCase()}<button title="关闭" onClick={() => dialog.current?.close()}><X /></button></header>
        <div className={s.zoom}><button aria-label="切换原图大小" onClick={e=>{e.currentTarget.classList.toggle(s.actual)}}>
          {/* eslint-disable-next-line @next/next/no-img-element -- private attachment */}
          <img alt="原始截图" src={imageUrl(note.id, preview)} /></button></div>
        <footer>
          <button disabled={busy} onClick={() => void detach()}><Trash2 />移除</button>
          <a href={imageUrl(note.id, preview)} download><Download />下载原图</a>
          <button disabled={busy || !editor} onClick={() => analyze('ocr')}><ScanText />本地提取文字</button>
          {aiAvailable && <button className={s.primary} disabled={busy || !editor} onClick={() => analyze('ai')}><Sparkles />AI 分析并追加</button>}
        </footer>
      </>}
    </NoteDialog>
  </Root>

  function categoryButton(folder:string) {
    return <button key={folder} className={defenseFolders.includes(folder)?s.child:undefined}
      disabled={busy} title={folder} aria-current={!graph && (lib.active ? filter===folder : !home && note.folder===folder)}
      onClick={()=>void browse(folder)}><Folder/><span>{shortFolder(folder)}</span>{counts.has(folder) && <small>{counts.get(folder)}</small>}</button>
  }

  function saveClick() {
    if (!note.id) {title.current?.focus();return}
    void flush().then(()=>lib.say('已保存到当前空间')).catch(()=>{})
  }
}
