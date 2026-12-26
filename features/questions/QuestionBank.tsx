'use client'

import Link from 'next/link'
import { draw } from './draw'
import { related } from '../desk/model'
import type { BankBridge } from '../desk/model'
import type { Dispatch, SetStateAction } from 'react'
import { useEffectEvent, useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { Archive, ArchiveRestore, ArrowLeft, ArrowRight, ChartColumn, BookOpen, ChevronDown, Copy, Database,
  Download, Ellipsis, Eye, EyeOff, Folder, ImagePlus, List, PanelLeft, Pencil, Plus, Search, Shuffle, Check,
  Star, Trash2, Upload, X, SlidersHorizontal, NotebookText } from 'lucide-react'
import StudyHeader from '@/features/study-plan/StudyHeader'
import { primary } from '@/features/study-records/RecordEditor'
import { appendImages, useImageInput } from './images'
import { download, readDraft, restore, save, write } from './client'
import { experimentProject, emptyImages, type Draft, type Question } from './model'
import Editor from './Editor'
import { defenseDate, defenseDates, defenseProject, questionLabel } from './defense'
import Pictures from './Pictures'
import AnswerBody from './AnswerBody'
import QuestionText from './QuestionText'
import Practice from './Practice'
import s from './bank.module.css'

const layouts = { split: '分栏', list: '列表', card: '卡片' }
type Layout = keyof typeof layouts
type View = '全部' | '收藏' | '错题本' | '已归档'
type Form = { fromImage?: boolean; item?: Question; initial: Draft; key: number }
const pad = (n: number) => String(n).padStart(2, '0')
const unique = (names: string[]) => Array.from(new Set(names.filter(Boolean)))

function Menu({ label, icon, children }: { label: string; icon: ReactNode; children: ReactNode }) {
  return <details className={s.menu} onToggle={e => {
    const el = e.currentTarget
    if (el.open) el.querySelector('summary')?.focus({ preventScroll: true })
  }} onBlur={e => {
    if (!e.currentTarget.contains(e.relatedTarget)) e.currentTarget.open = false
  }} onKeyDown={e => { if (e.key === 'Escape') e.currentTarget.open = false }}>
    <summary aria-label={label} title={label}>{icon}{label === '数据管理' && <span>{label}</span>}</summary>
    <div onClick={e => { e.currentTarget.closest('details')!.open = false }}>{children}</div>
  </details>
}

export default function QuestionBank({ owner, initial, startPractice, desk, update }: {
  desk?: BankBridge
  update?: Dispatch<SetStateAction<Question[]>>
  owner: number
  initial: Question[]
  startPractice: boolean
}) {
  const [localItems, setLocalItems] = useState(initial)
  const items=update ? initial : localItems
  const setItems=update ?? setLocalItems
  const [started, setPractice] = useState(startPractice && initial.length > 0)
  const practice=desk ? desk.target.view==='practice' : started
  const active=desk?.active ?? true
  const [layout, setLayout] = useState<Layout>(desk?'list':'split')
  const [filters,showFilters]=useState(false)
  const [size,setSize]=useState(0)
  const [deck,setDeck]=useState<Question[]>()
  const focus=desk?.task
  const pool=useMemo(()=>focus?related(items,focus):items,[focus,items])
  const [view, setView] = useState<View>('全部')
  const [project, setProject] = useState('')
  const [category, setCategory] = useState('')
  const [date, setDate] = useState('')
  const dates = useMemo(() => defenseDates(items), [items])
  const activeDate = dates.includes(date) ? date : ''
  const [query, setQuery] = useState('')
  const [selected, setSelected] = useState('')
  const [revealed, setRevealed] = useState('')
  const [opened, setOpened] = useState<string[]>([])
  const [limit, setLimit] = useState(50)
  const [directory, setDirectory] = useState(false)
  const [autoFormat, setAutoFormat] = useState(false)
  const [form, setForm] = useState<Form>()
  const [message, setMessage] = useState('')
  const [busy, setBusy] = useState(false)
  const [preview, setPreview] = useState('')
  const lightbox = useRef<HTMLDialogElement>(null)
  const search = useRef<HTMLInputElement>(null)
  const input = useRef<HTMLInputElement>(null)
  const reader = useRef<HTMLDivElement>(null)
  const toc = useRef<HTMLElement>(null)
  const list = layout === 'list'
  const over = useImageInput(active && !practice && !form && !preview, 'q', (_, files) => {
    void run(async () => {
      const next = newForm()
      next.initial.images = await appendImages(next.initial.images, 'q', files)
      setForm({ ...next, fromImage: true })
    })
  })
  const projects = useMemo(() => unique(items.map(t => t.project)), [items])
  const categories = useMemo(() => unique(items.map(t => t.c)), [items])
  const terms = useMemo(() => query.trim().toLowerCase().split(/\s+/).filter(Boolean), [query])
  const filtered = useMemo(() => pool.filter(t => {
    if ((project && (t.project || '未分项目') !== project) || (category && category !== t.c)) return false
    if (activeDate && defenseDate(t) !== activeDate) return false
    if (!terms.length) return true
    const text = [t.q, t.a, t.c, t.project, defenseDate(t)].join(' ').toLowerCase()
    return terms.every(term => text.includes(term))
  }), [pool, project, category, activeDate, terms])
  const groups = useMemo(() => ({
    全部: filtered.filter(t => !t.archived),
    收藏: filtered.filter(t => !t.archived && t.fav),
    错题本: filtered.filter(t => !t.archived && t.mistakes > 0),
    已归档: filtered.filter(t => t.archived),
  }), [filtered])
  const results = groups[view]
  const index = Math.max(0, results.findIndex(t => t.id === selected))
  const current = results[index]
  useEffect(() => {
    const nav = toc.current
    const active = nav?.querySelector<HTMLElement>('button[aria-pressed=true]')
    if (!nav || !active || !nav.clientHeight) return
    const top = active.offsetTop, bottom = top + active.offsetHeight
    if (top < nav.scrollTop + 48 || bottom > nav.scrollTop + nav.clientHeight) {
      nav.scrollTop = top - nav.clientHeight / 3
    }
  }, [index, directory, layout, practice, current?.id])
  const expanded = new Set(opened)
  const expandAll = list && results.length > 0 && results.every(t => expanded.has(t.id))

  const highlight = useMemo(() => {
    if (!terms.length) return (value: string) => value
    const pattern = terms.map(term => term.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|')
    const matcher = new RegExp('(' + pattern + ')', 'ig')
    return (value: string) => value.split(matcher).map((str, i) => i % 2 ? <mark key={i}>{str}</mark> : str)
  }, [terms])

  function select(id = '') {
    setSelected(id)
    setRevealed('')
    setOpened([])
    setDirectory(false)
    if (!list && id && reader.current && reader.current.getBoundingClientRect().top < 80) {
      reader.current.scrollIntoView({ block: 'start', behavior: 'instant' })
    }
  }
  function reset(nextView: View = '全部', id = '') {
    setQuery(''); setProject(''); setCategory(''); setDate(''); setView(nextView); setLimit(50)
    select(id)
  }
  const target=desk?.target
  const handled=useRef<typeof target>(undefined)
  const navigate=useEffectEvent(()=>{
    if (!active || !target || handled.current===target) return
    handled.current=target
    if (target.view==='practice') {
      if(!started){
        if(!results.length || view==='已归档'){desk?.go('bank');return}
        setDeck(draw(results,0))
        setPractice(true)
      }
      return
    }
    if(target.task){reset();return}
    if (target.id) {
      const archived=items.find(q=>q.id===target.id)?.archived
      reset(archived?'已归档':target.view==='mistakes'?'错题本':'全部',target.id)
      desk?.clearTask()
      const pos=items.filter(q=>q.archived===!!archived).findIndex(q=>q.id===target.id)
      setLimit(Math.max(50,pos+1))
      setOpened([target.id])
      requestAnimationFrame(()=>document.getElementById('question-'+target.id)?.scrollIntoView({block:'center'}))
    } else if (target.view==='mistakes' && view!=='错题本') reset('错题本')
    else if (target.view==='bank' && view==='错题本') reset()
  })
  useEffect(()=>{
    if(!target || !active)return
    const frame=requestAnimationFrame(()=>navigate())
    return ()=>cancelAnimationFrame(frame)
  },[target,active])
  function changeLayout(next: Layout) {
    setLayout(next)
    setDirectory(false)
    setOpened([])
    setRevealed('')
    try { localStorage.setItem('tiyu:layout', next) } catch {}
  }
  useEffect(() => {
    if(desk)return
    try {
      const value = localStorage.getItem('tiyu:layout')
      if (value === 'list' || value === 'card') setLayout(value)
    } catch {}
  }, [desk])
  useEffect(() => {
    if (!message) return
    const timer = window.setTimeout(() => setMessage(''), 4200)
    return () => window.clearTimeout(timer)
  }, [message])
  useEffect(() => {
    function keyboard(event: KeyboardEvent) {
      if (!active || practice || form || lightbox.current?.open || event.isComposing || event.ctrlKey || event.metaKey || event.altKey) return
      if (event.target === search.current) {
        if (event.key === 'Escape') { setQuery(''); search.current?.blur() }
        if (event.key === 'Enter' && current) { select(current.id); if(desk)setOpened([current.id]); search.current?.blur() }
        return
      }
      if (document.querySelector('dialog[open]')) return
      if (event.key === '/') { event.preventDefault(); search.current?.focus(); return }
      if (list || event.target instanceof HTMLSelectElement) return
      const delta = event.key === 'ArrowLeft' ? -1 : event.key === 'ArrowRight' ? 1 : 0
      if (delta && results[index + delta]) select(results[index + delta].id)
    }
    document.addEventListener('keydown', keyboard)
    return () => document.removeEventListener('keydown', keyboard)
  })

  async function run(fn: () => Promise<void>) {
    if (busy) return
    setBusy(true)
    try { await fn() }
    catch (e) { setMessage(e instanceof Error ? e.message : '操作失败，请重试。') }
    finally { setBusy(false) }
  }
  function newForm(p = project, c = category): Form {
    return { key: Date.now(), initial: { q: '', a: '', c, project: p === '未分项目' ? '' : p,
      fav: view === '收藏', archived: false, mistakes: 0, images: emptyImages() } }
  }
  function store(item: Question) {
    setItems(prev => prev.some(t => t.id === item.id) ? prev.map(t => t.id === item.id ? item : t) : [item, ...prev])
  }
  function enterPractice() {
    if(desk && !started){
      if(!results.length || view==='已归档')return
      setDeck(draw(results,0))
    }
    setRevealed('')
    setOpened([])
    setPractice(true)
    desk?.go('practice')
    setDirectory(false)
    setMessage('')
  }
  async function record(item: Question) {
    const { id, revision } = item
    const next = await write(owner, { type: 'mistake', id, revision })
    const row = { ...item, revision: next, mistakes: Math.min(2147483647, item.mistakes + 1) }
    store(row)
    return row
  }
  function mastered(item: Question) {
    void run(async () => {
      const revision = await write(owner, { type: 'mastered', id: item.id, revision: item.revision })
      store({ ...item, revision, mistakes: 0 })
      if (view === '错题本') select(results[index + 1]?.id || results[index - 1]?.id)
      setMessage('已移出错题本')
    })
  }
  function importQuestions(source: File) {
    void run(async () => {
      const n = await restore(source, owner, items, store)
      reset()
      setMessage(`已导入 ${n} 道题，重复内容已跳过`)
    })
  }
  function mark(item: Question, change: 'fav' | 'archived') {
    void run(async () => {
      const next = { ...item, [change]: !item[change] }
      const { id, revision, fav, archived } = next
      const rev = await write(owner, { type: 'mark', id, revision, fav, archived })
      store({ ...next, revision: rev })
      if (change === 'archived' || (view === '收藏' && !fav)) select(results[index + 1]?.id || results[index - 1]?.id)
      setMessage(change === 'fav' ? (fav ? '已加入收藏' : '已取消收藏') : (archived ? '已归档，可在「已归档」中恢复' : '已恢复到我的题库'))
    })
  }
  function remove(item: Question) {
    if (!window.confirm('删除这道题和全部配图？此操作无法撤销。')) return
    void run(async () => {
      await write(owner, { type: 'delete', id: item.id, revision: item.revision })
      setItems(prev => prev.filter(t => t.id !== item.id))
      select(results[index + 1]?.id || results[index - 1]?.id)
      setMessage('题目已删除')
    })
  }
  function actions(t: Question) {
    const linked=desk?.linked(t.id)
    const association=desk && <button disabled={busy} onClick={()=>desk.link(t)}><NotebookText/>{linked?'修改关联':'关联笔记'}</button>
    return <>
      {desk && linked && <button className={s.noteLink} onClick={()=>desk.go('notes',{id:linked.id})} title={linked.title}>查看笔记</button>}
      <button disabled={busy} aria-pressed={t.fav} className={s.star} aria-label={t.fav ? '取消收藏' : '收藏题目'}
        onClick={() => mark(t, 'fav')}><Star fill={t.fav ? 'currentColor' : 'none'} /></button>
      <Menu label="更多操作" icon={<Ellipsis />}>
        {association}
        <button disabled={busy} onClick={() => run(async () => setForm({ item: t, initial: await readDraft(t), key: Date.now() }))}>
          <Pencil />编辑题目</button>
        <button disabled={busy} onClick={() => mark(t, 'archived')}>
          {t.archived ? <ArchiveRestore /> : <Archive />}{t.archived ? '恢复题目' : '归档题目'}</button>
        {!!t.mistakes && !t.archived && <button disabled={busy} onClick={() => mastered(t)}><Check />移出错题本</button>}
        <button disabled={busy} className={s.danger} onClick={() => remove(t)}><Trash2 />删除题目</button>
      </Menu>
    </>
  }
  function zoom(src: string) { setPreview(src); lightbox.current?.showModal() }
  function answer(t: Question, concealed: boolean) {
    return <div className={s.answer}>
      <header>
        {!list && <button onClick={() => setRevealed(concealed ? t.id : '')} aria-expanded={!concealed}>
          {concealed ? '查看答案' : '收起答案'}{concealed ? <Eye /> : <EyeOff />}</button>}
        {!concealed && t.a && <button aria-label="复制答案" title="复制答案" onClick={async () => {
          try { await navigator.clipboard.writeText(t.a); setMessage('答案已复制') }
          catch { setMessage('请选中答案手动复制') }
        }}><Copy /></button>}
      </header>
      {!concealed && <AnswerBody item={t} highlight={highlight} zoom={zoom} />}
    </div>
  }
  const empty = <div className={s.empty}>
    <Search /><h2>{query || category || activeDate || project ? '没有找到匹配的题目' : `暂无${view === '全部' ? '' : view}题目`}</h2>
    {focus || query || category || activeDate || project || view !== '全部'
      ? <button onClick={() => {desk?.clearTask();reset();desk?.go('bank')}}>查看全部题目</button>
      : <button data-primary className={primary} onClick={() => setForm(newForm())}>添加题目</button>}
  </div>

  const transfers=<>
    <button disabled={busy} onClick={()=>input.current?.click()}><Upload/>导入备份</button>
    <button disabled={busy || !items.length} onClick={()=>run(()=>download(items))}><Download/>导出个人题库</button>
  </>
  const uploader=<input ref={input} hidden type="file" aria-label="导入 JSON" accept=".json,application/json" onChange={e=>{
    const file=e.target.files?.[0]
    e.target.value=''
    if(file)importQuestions(file)
  }}/>
  return <section className={s.bank} data-simple={!!desk} aria-label="题屿" data-layout={practice ? 'card' : layout} data-directory={directory}>
    {started && <div hidden={!practice}><Practice desk={desk} initialDeck={deck} initialLimit={size} pool={items} initialProject={project} initialDate={activeDate} initialCategory={category} initialScope={view === '已归档' ? '全部' : view}
      record={record} zoom={zoom} leave={review => {
        setPractice(false);setDeck(undefined)
        if (desk) {
          if(review)desk.clearTask()
          desk.go(review || view==='错题本'?'mistakes':'bank')
        }
        else if (startPractice) window.history.replaceState(null, '', '/study/questions')
        if (review) reset('错题本')
        window.scrollTo({ top: 0, behavior: 'instant' })
      }} /></div>}
    {!practice && <>
    {uploader}
    {desk?<div className={s.deskHeader}>
      <div><h1>刷题</h1>{desk.summary}</div>
      <div>
        {!!items.length && <button className={s.create} disabled={busy} onClick={()=>setForm(newForm())}><Plus/>添加题目</button>}
        {(started || (items.length>0 && view!=='已归档')) && <button className={s.begin} disabled={busy || (!started && !results.length)} onClick={enterPractice}>
          <Shuffle/>{started?'继续刷题':'开始刷题'}</button>}
        {!!items.length && <Menu label="更多题库操作" icon={<Ellipsis/>}>{transfers}</Menu>}
      </div>
    </div>:<StudyHeader title="我的题库" subtitle={items.length ? `${items.length} 道题 · ${projects.length} 个项目` : '仅自己可见'}>
      <Link href="/study" prefetch={false} className={s.back}><ArrowLeft />学习计划</Link>
      <Link href="/study/questions/experiments" prefetch={false} className={s.back}><ChartColumn />实验结果对比</Link>
      {!!items.length && <Menu label="数据管理" icon={<Database />}>{transfers}</Menu>}
      {!!items.length && <><button className={s.practice} disabled={busy} onClick={enterPractice}><Shuffle />刷题模式</button>
      <button data-primary className={primary + ' !min-h-10 max-sm:!px-2'} disabled={busy} onClick={() => setForm(newForm())}><Plus />添加题目</button></>}
    </StudyHeader>}
    {focus && <div className={s.task}>练习 · {focus.title}<button onClick={desk?.clearTask}>全部题目<X/></button></div>}
    {!items.length ? <div className={s.welcome}>
      <div className={s.paper} aria-hidden="true"><BookOpen /></div>
      <h2>添加第一道题</h2>
      <p>把截图拖到这里，或直接粘贴剪贴板里的图片。</p>
      <div className="flex flex-wrap items-center justify-center gap-3">
        <button data-primary className={primary} disabled={busy} onClick={() => setForm(newForm())}><Plus />添加题目</button>
        <button disabled={busy} onClick={() => input.current?.click()}><Upload />导入备份</button>
      </div>
    </div> : <>
    <div className={s.filters}>
      <label className={s.search}><Search /><input ref={search} value={query} aria-label="搜索题目或答案"
        placeholder="搜索题目或答案" onChange={e => { setQuery(e.target.value); select(); setDirectory(layout === 'split' && !!e.target.value) }} />
        {query ? <button aria-label="清空搜索" onClick={() => { setQuery(''); select() }}><X /></button> : !desk && <kbd>/</kbd>}
      </label>
      {desk && <button className={s.refine} aria-expanded={filters} onClick={()=>showFilters(!filters)}><SlidersHorizontal/>
        筛选{(project||category||activeDate||size>0)?' · 已选':''}</button>}
      {(!desk || filters) && <div className={s.selects}>
        <label><Folder /><select aria-label="按项目筛选" value={project} onChange={e => { setProject(e.target.value); setDate(''); setCategory(''); select() }}>
          <option value="">全部项目</option>
          {unique(items.map(t => t.project || '未分项目')).map(name => <option key={name}>{name}</option>)}
        </select><ChevronDown /></label>
        <label><select aria-label="按分类筛选" value={category} onChange={e => { setCategory(e.target.value); select() }}>
          <option value="">全部分类</option>
          {categories.map(name => <option key={name}>{name}</option>)}
        </select><ChevronDown /></label>
        {dates.length > 0 && (!project || project === defenseProject) && <label className={s.date}>
          <select aria-label="按答辩日期和期次筛选" value={activeDate} onChange={e => { setDate(e.target.value); select() }}>
            <option value="">答辩日期 · 全部期次</option>
            {dates.map(day => <option key={day}>{day}</option>)}
          </select><ChevronDown />
        </label>}
        {desk && <label><select aria-label="本轮题量" value={size} onChange={e=>setSize(Number(e.target.value))}>
          <option value={0}>全部题量</option>{[5,10,20,50].map(n=><option key={n} value={n}>最多 {n} 道</option>)}
        </select><ChevronDown/></label>}
        {desk && <button onClick={()=>{reset(view);setSize(0)}}>重置</button>}
      </div>}
      {!desk && <div role="group" aria-label="阅读方式" className={s.modes}>
        {(Object.keys(layouts) as Layout[]).map(k => <button key={k} aria-label={layouts[k]} title={layouts[k]}
          aria-pressed={layout === k} onClick={() => changeLayout(k)}>
          {k === 'split' ? <PanelLeft /> : k === 'list' ? <List /> : <BookOpen />}<span>{layouts[k]}</span>
        </button>)}
      </div>}
    </div>
    <nav aria-label="题目筛选" className={s.tabs}>
      {(Object.keys(groups) as View[]).map(k => <button key={k} aria-pressed={view === k}
        onClick={() => { if (k==='错题本' || view==='错题本') desk?.go(k==='错题本'?'mistakes':'bank'); setView(k); select() }}>{k} {groups[k].length}</button>)}
      {!desk && list && <button onClick={() => setOpened(expandAll ? [] : results.map(t => t.id))}>{expandAll ? '全部收起' : '全部展开'}</button>}
      {layout === 'split' && <button aria-label="题目目录" aria-expanded={directory} onClick={() => { setDirectory(!directory); setRevealed('') }}><List />目录</button>}
    </nav>
    <div className={s.content}>
      {layout === 'split' && <aside ref={toc} aria-label="题目目录" className={s.toc}>
        <h2>题目目录 <small>{results.length} 道</small></h2>
        {results.slice(0, Math.max(limit, index + 1)).map((t, i) => <button key={t.id} aria-pressed={t === current} onClick={() => select(t.id)}>
          <small>{pad(i + 1)}</small><span>{highlight(t.q.split('\n')[0].replace(/\\[()]/g, '').replace(/_\{([^}]+)\}/g, '_$1') || '图片题')}</span>
        </button>)}
        {results.length > Math.max(limit, index + 1) &&
          <button onClick={() => setLimit(Math.max(limit, index + 1) + 50)}>继续显示（{Math.max(limit, index + 1)} / {results.length}）</button>}
        {!results.length && <p className="py-4 text-sm text-slate-500">暂无匹配题目</p>}
      </aside>}
      <div ref={reader} className={s.reader}>
        {!current ? empty : list ? <>
          {results.slice(0, limit).map((t, i) => <article className={s.row} key={t.id} id={'question-'+t.id} data-open={expanded.has(t.id)}>
            <header>
              <button aria-expanded={expanded.has(t.id)} onClick={() => {
                setSelected(t.id)
                setOpened(expanded.has(t.id) ? opened.filter(id => id !== t.id) : [...opened, t.id])
              }}><b>{pad(i + 1)}</b><span>{highlight(t.q || '图片题')}</span><small>{questionLabel(t)}{t.mistakes > 0 && ` · 错 ${t.mistakes} 次`}</small><ChevronDown /></button>
              {(!desk || expanded.has(t.id)) && actions(t)}
            </header>
            {(!desk || !t.q || expanded.has(t.id)) && <Pictures item={t} side="q" zoom={zoom} />}
            {expanded.has(t.id) && answer(t, false)}
          </article>)}
          {results.length > limit && <button onClick={() => setLimit(limit + 50)}>继续显示（{limit} / {results.length}）</button>}
        </> : <article className={s.card}>
          <div className={s.cover}>
            <header>
              <span>{questionLabel(current)}{current.mistakes > 0 && ` · 错 ${current.mistakes} 次`}</span>
              {actions(current)}
            </header>
            <QuestionText title text={current.q || '图片题'} highlight={highlight} />
          </div>
          <Pictures item={current} side="q" zoom={zoom} />
          {answer(current, revealed !== current.id)}
        </article>}
        {!list && current && <footer className={s.pager}>
          <button disabled={!index} onClick={() => select(results[index - 1].id)}><ArrowLeft />上一题</button>
          <span>{pad(index + 1)} / {pad(results.length)}</span>
          <button disabled={index === results.length - 1} onClick={() => select(results[index + 1].id)}>下一题<ArrowRight /></button>
        </footer>}
      </div>
    </div>
    </>}
    {over && <div role="status" className={s.dropOverlay}><ImagePlus />松开图片，添加到新题目</div>}
    {form && <Editor key={form.key} auto={autoFormat} setAuto={setAutoFormat} fromImage={!!form.fromImage} initial={form.initial} editing={!!form.item} categories={categories}
      projects={projects} close={() => { setAutoFormat(false); setForm(undefined) }} submit={async (draft, again) => {
        if (draft.project === experimentProject) throw new Error('请在「实验结果对比」板块添加实验记录。')
        const row = await save(owner, draft, form.item)
        store(row); reset(row.archived ? '已归档' : '全部', row.id)
        if(desk && !again)desk.go('bank',{id:row.id})
        if (!again) setAutoFormat(false)
        setForm(again ? newForm(row.project, row.c) : undefined)
        setMessage('题目已保存')
      }} />}
    </>}
    <dialog className={s.zoom} ref={lightbox} onClose={() => setPreview('')} aria-label="配图预览"
      onClick={() => lightbox.current?.close()}>
      <button aria-label="关闭预览"><X /></button>
      {/* eslint-disable-next-line @next/next/no-img-element -- authenticated source */}
      {preview && <img src={preview} alt="配图预览" />}
    </dialog>
    {(busy || message) && <p role="status" className={s.toast}>{busy ? '处理中…' : message}</p>}
  </section>
}
