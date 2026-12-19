'use client'

import Link from 'next/link'
import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { Archive, ArchiveRestore, ArrowLeft, ArrowRight, Check, ChevronDown, Copy, Database,
  Download, Ellipsis, Eye, EyeOff, Folder, Layers, List, Palette, Pencil, Plus, Search,
  Star, Trash2, Upload, X } from 'lucide-react'
import { download, imageUrl, readDraft, restore, save, write } from './client'
import { emptyImages, type Draft, type Question } from './model'
import { samples } from './examples'
import Editor from './Editor'
import s from './bank.module.css'

const themes = { blue: '蓝白分栏', dark: '深色列表', orange: '橙色卡片' }
type Theme = keyof typeof themes
type View = '全部' | '收藏' | '已归档'
type Form = { item?: Question; initial: Draft; key: number }
const pad = (n: number) => String(n).padStart(2, '0')
const unique = (names: string[]) => Array.from(new Set(names.filter(Boolean)))

function Menu({ label, icon, children }: { label: string; icon: ReactNode; children: ReactNode }) {
  return <details className={s.menu} onToggle={e => {
    const el = e.currentTarget
    if (el.open) el.querySelector('summary')?.focus({ preventScroll: true })
  }} onBlur={e => {
    if (!e.currentTarget.contains(e.relatedTarget)) e.currentTarget.open = false
  }} onKeyDown={e => { if (e.key === 'Escape') e.currentTarget.open = false }}>
    <summary aria-label={label} title={label}>{icon}{label === '样式' && <span>{label}</span>}</summary>
    <div onClick={e => { e.currentTarget.closest('details')!.open = false }}>{children}</div>
  </details>
}

function Pictures({ item, side, zoom }: { item: Question; side: 'q' | 'a'; zoom: (url: string) => void }) {
  const count = side === 'q' ? item.qCount : item.aCount
  if (!count) return null
  return <div className={s.pics}>
    {Array.from({ length: count }, (_, index) => {
      const src = `${imageUrl(item)}&side=${side}&index=${index}`
      return <button key={src} onClick={() => zoom(src)} title="放大图片">
        {/* eslint-disable-next-line @next/next/no-img-element -- the private route needs the session cookie */}
        <img loading="lazy" src={src} alt={`${side === 'q' ? '题目' : '答案'}配图 ${index + 1}`} />
      </button>
    })}
  </div>
}

export default function QuestionBank({ owner, initial }: { owner: number; initial: Question[] }) {
  const [items, setItems] = useState(initial)
  const [showSamples, setShowSamples] = useState(!initial.length)
  const [theme, setTheme] = useState<Theme>('blue')
  const [view, setView] = useState<View>('全部')
  const [project, setProject] = useState('')
  const [category, setCategory] = useState('')
  const [query, setQuery] = useState('')
  const [selected, setSelected] = useState('')
  const [hidden, setHidden] = useState(false)
  const [opened, setOpened] = useState<string[]>([])
  const [limit, setLimit] = useState(50)
  const [directory, setDirectory] = useState(false)
  const [form, setForm] = useState<Form>()
  const [message, setMessage] = useState('')
  const [busy, setBusy] = useState(false)
  const [preview, setPreview] = useState('')
  const lightbox = useRef<HTMLDialogElement>(null)
  const search = useRef<HTMLInputElement>(null)
  const input = useRef<HTMLInputElement>(null)
  const reader = useRef<HTMLDivElement>(null)
  const dark = theme === 'dark'
  const source = showSamples ? samples : items
  const projects = unique([...items, ...samples].map(t => t.project))
  const categories = unique([...items, ...samples].map(t => t.c))
  const terms = useMemo(() => query.trim().toLowerCase().split(/\s+/).filter(Boolean), [query])
  const filtered = useMemo(() => source.filter(t => {
    if ((project && (t.project || '未分项目') !== project) || (category && category !== t.c)) return false
    if (!terms.length) return true
    const text = [t.q, t.a, t.c, t.project].join(' ').toLowerCase()
    return terms.every(term => text.includes(term))
  }), [source, project, category, terms])
  const groups = {
    全部: filtered.filter(t => !t.archived),
    收藏: filtered.filter(t => !t.archived && t.fav),
    已归档: filtered.filter(t => t.archived),
  }
  const results = groups[view]
  const index = Math.max(0, results.findIndex(t => t.id === selected))
  const current = results[index]
  const expanded = new Set(opened)
  const expandAll = results.length > 0 && results.every(t => expanded.has(t.id))

  function highlight(value: string) {
    if (!terms.length) return value
    const pattern = terms.map(term => term.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|')
    return value.split(new RegExp('(' + pattern + ')', 'ig')).map((str, i) => i % 2 ? <mark key={i}>{str}</mark> : str)
  }

  function select(id = '') {
    setSelected(id)
    setHidden(false)
    setDirectory(false)
    reader.current?.scrollTo(0, 0)
    if (!dark) window.scrollTo(0, 0)
  }
  function reset(nextView: View = '全部', id = '') {
    setQuery(''); setProject(''); setCategory(''); setView(nextView); setLimit(50)
    setOpened(id ? [id] : []); select(id)
  }
  function changeTheme(next: Theme) {
    setTheme(next)
    setDirectory(false)
    if (current) setOpened([current.id])
    try { localStorage.setItem('tiyu:theme', next) } catch {}
  }
  useEffect(() => {
    try {
      const value = localStorage.getItem('tiyu:theme')
      if (value === 'dark' || value === 'orange') setTheme(value)
    } catch {}
  }, [])
  useEffect(() => {
    if (!message) return
    const timer = window.setTimeout(() => setMessage(''), 4200)
    return () => window.clearTimeout(timer)
  }, [message])
  useEffect(() => {
    function keyboard(event: KeyboardEvent) {
      if (form || lightbox.current?.open || event.isComposing || event.ctrlKey || event.metaKey || event.altKey) return
      if (event.target === search.current) {
        if (event.key === 'Escape') { setQuery(''); search.current?.blur() }
        if (event.key === 'Enter' && current) { select(current.id); setOpened([current.id]); search.current?.blur() }
        return
      }
      if (event.key === '/') { event.preventDefault(); search.current?.focus(); return }
      if (dark || (event.target instanceof HTMLSelectElement)) return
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
      fav: view === '收藏', archived: false, images: emptyImages() } }
  }
  function store(item: Question) {
    setItems(prev => prev.some(t => t.id === item.id) ? prev.map(t => t.id === item.id ? item : t) : [item, ...prev])
    setShowSamples(false)
  }
  function importQuestions(source: File | Question[]) {
    void run(async () => {
      const n = await restore(source, owner, items, store)
      setShowSamples(false)
      reset()
      setMessage(`已导入 ${n} 道题，重复内容已跳过`)
    })
  }
  function mark(item: Question, change: 'fav' | 'archived') {
    void run(async () => {
      const next = { ...item, [change]: !item[change] }
      if (!item.revision) {
        const row = await save(owner, await readDraft(next))
        store(row)
        reset(row.archived ? '已归档' : '全部', row.id)
        setMessage('示例已保存到个人题库')
        return
      }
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
    return <>
      <button disabled={busy} aria-pressed={t.fav} className={s.star} aria-label={t.fav ? '取消收藏' : '收藏题目'}
        onClick={() => mark(t, 'fav')}><Star fill={t.fav ? 'currentColor' : 'none'} /></button>
      <Menu label="更多操作" icon={<Ellipsis />}>
        <button disabled={busy} onClick={() => run(async () => setForm({ item: t, initial: await readDraft(t), key: Date.now() }))}>
          <Pencil />{t.revision ? '编辑题目' : '编辑并存入题库'}</button>
        <button disabled={busy} onClick={() => mark(t, 'archived')}>
          {t.archived ? <ArchiveRestore /> : <Archive />}{t.archived ? '恢复题目' : '归档题目'}</button>
        {!!t.revision && <button disabled={busy} className={s.danger} onClick={() => remove(t)}><Trash2 />删除题目</button>}
      </Menu>
    </>
  }
  function zoom(src: string) { setPreview(src); lightbox.current?.showModal() }
  function answer(t: Question, concealed: boolean) {
    return <div className={s.answer}>
      <header>
        {!dark && <button onClick={() => setHidden(!hidden)} aria-expanded={!hidden}>
          {hidden ? '查看答案' : '答案'}{hidden ? <Eye /> : <EyeOff />}</button>}
        {!concealed && t.a && <button aria-label="复制答案" title="复制答案" onClick={async () => {
          try { await navigator.clipboard.writeText(t.a); setMessage('答案已复制') }
          catch { setMessage('请选中答案手动复制') }
        }}><Copy /></button>}
      </header>
      {!concealed && <><p>{highlight(t.a)}</p><Pictures item={t} side="a" zoom={zoom} /></>}
    </div>
  }
  const empty = <div className={s.empty}>
    <Search /><h2>{query || category || project ? '没有找到匹配的题目' : `暂无${view === '全部' ? '' : view}题目`}</h2>
    {query || category || project || view !== '全部'
      ? <button onClick={() => reset()}>查看全部题目</button>
      : <button className={s.primary} onClick={() => setForm(newForm())}>添加题目</button>}
  </div>

  return <main className={s.bank} data-theme={theme} data-directory={directory}>
    <div className={s.brand}>
      <Link href="/" title="返回博客" aria-label="返回博客"><ArrowLeft /></Link>
      <h1><Layers />题屿</h1>
      <Menu label="数据管理" icon={<Database />}>
        <button disabled={busy} onClick={() => input.current?.click()}><Upload />导入备份</button>
        <button disabled={busy || !items.length} onClick={() => run(() => download(items))}><Download />导出个人题库</button>
        <button disabled={busy} onClick={() => importQuestions(samples.filter(t => t.project !== '通识学习'))}>
          <Folder />导入项目示例题</button>
        <button onClick={() => { setShowSamples(!showSamples); reset() }}>
          {showSamples ? <EyeOff /> : <Eye />}{showSamples ? '隐藏示例题' : '显示示例题'}</button>
      </Menu>
      <input ref={input} hidden type="file" aria-label="导入 JSON" accept=".json,application/json" onChange={e => {
        const file = e.target.files?.[0]
        e.target.value = ''
        if (file) importQuestions(file)
      }} />
    </div>
    <div className={s.tools}>
      <span>{showSamples ? '示例题' : '我的题库'}{current && '　/　' + [current.project, current.c].filter(Boolean).join('　/　')}</span>
      <Menu label="样式" icon={<Palette />}>
        {(Object.keys(themes) as Theme[]).map(k => <button key={k} onClick={() => changeTheme(k)}>
          {theme === k && <Check />}{themes[k]}</button>)}
      </Menu>
      <button className={s.primary} disabled={busy} onClick={() => setForm(newForm())}><Plus />添加题目</button>
    </div>
    <div className={s.filters}>
      {dark && <h2>{showSamples ? '示例题' : '我的题库'} <small>{pad(results.length)}</small></h2>}
      <label className={s.search}><Search /><input ref={search} value={query} aria-label="搜索题目或答案"
        placeholder="搜索题目或答案" onChange={e => { setQuery(e.target.value); select(); setDirectory(!!e.target.value) }} />
        {query ? <button aria-label="清空搜索" onClick={() => { setQuery(''); select() }}><X /></button> : <kbd>/</kbd>}
      </label>
      <div className={s.selects}>
        <label><Folder /><select aria-label="按项目筛选" value={project} onChange={e => { setProject(e.target.value); select() }}>
          <option value="">全部项目</option>
          {unique(source.map(t => t.project || '未分项目')).map(name => <option key={name}>{name}</option>)}
        </select><ChevronDown /></label>
        <label><select aria-label="按分类筛选" value={category} onChange={e => { setCategory(e.target.value); select() }}>
          <option value="">全部分类</option>
          {unique(source.map(t => t.c)).map(name => <option key={name}>{name}</option>)}
        </select><ChevronDown /></label>
      </div>
      <nav>
        {(Object.keys(groups) as View[]).map(k => <button key={k} aria-pressed={view === k}
          onClick={() => { setView(k); select() }}>{k} {groups[k].length}</button>)}
        {dark ? <button onClick={() => setOpened(expandAll ? [] : results.map(t => t.id))}>{expandAll ? '全部收起' : '全部展开'}</button>
          : <button aria-label="题目目录" aria-expanded={directory} onClick={() => setDirectory(!directory)}><List /></button>}
      </nav>
    </div>
    {!dark && <aside aria-label="题目目录" className={s.toc}>
      {results.map((t, i) => <button key={t.id} aria-pressed={t === current} onClick={() => select(t.id)}>
        <span>{highlight(t.q || '图片题')}</span><small>{pad(i + 1)}</small>
      </button>)}
      {!results.length && directory && empty}
    </aside>}
    <div ref={reader} className={s.reader}>
      {!current ? empty : dark ? <>
        {results.slice(0, limit).map((t, i) => <article className={s.row} key={t.id}>
          <header>
            <button aria-expanded={expanded.has(t.id)} onClick={() => {
              setSelected(t.id)
              setOpened(expanded.has(t.id) ? opened.filter(id => id !== t.id) : [...opened, t.id])
            }}><b>{pad(i + 1)}</b><span>{highlight(t.q || '图片题')}</span><small>{t.project} · {t.c}</small><ChevronDown /></button>
            {actions(t)}
          </header>
          <Pictures item={t} side="q" zoom={zoom} />
          {expanded.has(t.id) && answer(t, false)}
        </article>)}
        {results.length > limit && <button onClick={() => setLimit(limit + 50)}>继续显示（{limit} / {results.length}）</button>}
      </> : <article className={s.card}>
        <div className={s.cover}>
          <header><b>{pad(index + 1)}</b> / {pad(results.length)}{actions(current)}</header>
          <h2>{highlight(current.q || '图片题')}</h2>
        </div>
        <Pictures item={current} side="q" zoom={zoom} />
        {answer(current, hidden)}
      </article>}
    </div>
    {!dark && current && <footer className={s.pager}>
      <button disabled={!index} onClick={() => select(results[index - 1].id)}><ArrowLeft />上一题</button>
      <span>{showSamples ? '示例题' : current.project || '未分项目'} · {current.c}</span>
      <button disabled={index === results.length - 1} onClick={() => select(results[index + 1].id)}>下一题<ArrowRight /></button>
    </footer>}
    {form && <Editor key={form.key} initial={form.initial} editing={!!form.item} categories={categories}
      projects={projects} close={() => setForm(undefined)} submit={async (draft, again) => {
        const row = await save(owner, draft, form.item)
        store(row); reset(row.archived ? '已归档' : '全部', row.id)
        setForm(again ? newForm(row.project, row.c) : undefined)
        setMessage('题目已保存')
      }} />}
    <dialog className={s.zoom} ref={lightbox} onClose={() => setPreview('')} aria-label="配图预览"
      onClick={() => lightbox.current?.close()}>
      <button aria-label="关闭预览"><X /></button>
      {/* eslint-disable-next-line @next/next/no-img-element -- authenticated source */}
      {preview && <img src={preview} alt="配图预览" />}
    </dialog>
    {(busy || message) && <p role="status" className={s.toast}>{busy ? '处理中…' : message}</p>}
  </main>
}
