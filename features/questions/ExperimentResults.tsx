'use client'

import Link from 'next/link'
import { useRef, useState } from 'react'
import { ArrowLeft, ArrowRight, Download, List, Pencil, Plus, Upload, X } from 'lucide-react'
import StudyHeader from '@/features/study-plan/StudyHeader'
import { primary } from '@/features/study-records/RecordEditor'
import { download, readDraft, restore, save } from './client'
import { emptyImages, experimentProject, type Draft, type Question } from './model'
import AnswerBody from './AnswerBody'
import QuestionText from './QuestionText'
import Pictures from './Pictures'
import Editor from './Editor'
import s from './bank.module.css'

type Form = { item?: Question; initial: Draft }

export default function ExperimentResults({ owner, initial, back }: { owner: number; initial: Question[]; back?:()=>void }) {
  const [items, setItems] = useState(initial)
  const [selected, setSelected] = useState('')
  const [directory, setDirectory] = useState(false)
  const [form, setForm] = useState<Form>()
  const [auto, setAuto] = useState(false)
  const [busy, setBusy] = useState(false)
  const [message, setMessage] = useState('')
  const [preview, setPreview] = useState('')
  const dialog = useRef<HTMLDialogElement>(null)
  const reader = useRef<HTMLDivElement>(null)
  const input = useRef<HTMLInputElement>(null)
  const categories = Array.from(new Set(items.map(t => t.c)))
  const index = Math.max(0, items.findIndex(t => t.id === selected))
  const current = items[index]

  function choose(id: string) {
    setSelected(id)
    setDirectory(false)
    if (reader.current && reader.current.getBoundingClientRect().top < 80) {
      reader.current.scrollIntoView({ block: 'start' })
    }
  }
  function zoom(src: string) {
    setPreview(src)
    dialog.current?.showModal()
  }
  function add(initialCategory = current?.c || '') {
    setForm({ initial: { project: experimentProject, q: '', a: '', c: initialCategory,
      fav: false, archived: false, mistakes: 0, images: emptyImages() } })
  }
  async function run(fn: () => Promise<void>) {
    setMessage('')
    setBusy(true)
    try { await fn() }
    catch (error) { setMessage(error instanceof Error ? error.message : '操作失败，请重试。') }
    finally { setBusy(false) }
  }
  return <section className={s.bank} data-layout="split" data-directory={directory} aria-label={experimentProject}>
    <StudyHeader embedded={!!back} title={experimentProject} subtitle={`${items.length} 条记录 · ${categories.length} 个分类`}>
      {back ? <button onClick={back}><ArrowLeft/>我的题库</button> : <Link href="/study/questions" prefetch={false} className={s.back}><ArrowLeft />我的题库</Link>}
      <button disabled={busy} onClick={() => input.current?.click()}><Upload />导入</button>
      <input hidden ref={input} type="file" accept=".json,application/json" aria-label="导入实验备份" onChange={e => {
        const file = e.target.files?.[0]
        e.target.value = ''
        if (file) void run(async () => {
          const n = await restore(file, owner, items, row => setItems(prev => [row, ...prev]), true)
          setMessage(`已导入 ${n} 条实验记录，重复内容已跳过`)
        })
      }} />
      <button disabled={busy || !current} onClick={() => run(() => download(items, experimentProject))}><Download />导出</button>
      <button data-primary disabled={busy} className={primary + ' !min-h-10'} onClick={() => add()}><Plus />添加记录</button>
    </StudyHeader>
    {message && <p className="mt-4 text-slate-600" role="status">{message}</p>}
    {!current ? <p className="py-16 text-center text-slate-500">暂无实验记录</p> : <>
      <div className={s.tabs + ' md:hidden'}>
        <span>{index + 1} / {items.length}</span>
        <button aria-label="实验目录" aria-expanded={directory} onClick={() => setDirectory(!directory)}>
          <List />{directory ? '返回正文' : '实验目录'}
        </button>
      </div>
      <div className={s.content + ' md:mt-6'}>
        <aside className={s.toc} aria-label="实验目录">
          <h2>实验目录 <small>{items.length} 条</small></h2>
          {items.map((t, i) => <button key={t.id} aria-pressed={t === current} onClick={() => choose(t.id)}>
            <small>{String(i + 1).padStart(2, '0')}</small><span>{t.q || t.c}</span>
          </button>)}
        </aside>
        <div className={s.reader} ref={reader}>
          <article className={s.card}>
            <div className={s.cover}>
              <header><span>{current.c}</span>
                <button disabled={busy} onClick={() => run(async () => {
                  setForm({ item: current, initial: await readDraft(current) })
                })}><Pencil />编辑</button>
              </header>
              <QuestionText title text={current.q || current.c} />
            </div>
            <Pictures item={current} side="q" zoom={zoom} />
            <div className={s.answer}><AnswerBody item={current} zoom={zoom} /></div>
          </article>
          <footer className={s.pager}>
            <button disabled={!index} onClick={() => choose(items[index - 1].id)}><ArrowLeft />上一条</button>
            <span>{index + 1} / {items.length}</span>
            <button disabled={index === items.length - 1} onClick={() => choose(items[index + 1].id)}>下一条<ArrowRight /></button>
          </footer>
        </div>
      </div>
    </>}
    {form && <Editor experiment key={form.item?.id ?? items.length} initial={form.initial} editing={!!form.item}
      auto={auto} setAuto={setAuto} fromImage={false} projects={[]} categories={categories}
      close={() => { setForm(undefined); setAuto(false) }} submit={async (draft, again) => {
        const row = await save(owner, draft, form.item)
        setItems(prev => form.item ? prev.map(t => t.id === row.id ? row : t) : [row, ...prev])
        choose(row.id)
        if (again) add(row.c)
        else { setForm(undefined); setAuto(false) }
      }} />}
    <dialog className={s.zoom} ref={dialog} onClose={() => setPreview('')} aria-label="配图预览"
      onClick={() => dialog.current?.close()}>
      <button aria-label="关闭预览"><X /></button>
      {/* eslint-disable-next-line @next/next/no-img-element -- authenticated source */}
      {preview && <img src={preview} alt="配图预览" />}
    </dialog>
  </section>
}
