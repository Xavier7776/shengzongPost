import { useDecision } from './WorkspaceDialogs'
import { useEffect, useEffectEvent, useRef, useState } from 'react'
import type { Editor } from '@tiptap/react'
import { notifyStorageChange, useStoredString } from '@/shared/browser-state'
import type { Analysis, Entry, Saved, Style } from './model'
import { imageUrl, message, original, request, type useNotebook } from './client'

import { mergeDraft, type Pending, type Plan, type Receipt } from './organize'

type Stage = { duplicate?: Entry; pending?: Pending; error?: string }
type Job = { file?: File; imageId: string; mode: 'ai' | 'ocr' | 'save' | 'route'; staged?: Promise<Stage> }
export function useCapture(owner: number, available: boolean, book: ReturnType<typeof useNotebook>, editor: Editor | null,
  locked: boolean, initial: Pending[], show: (note: Saved) => void, onReceive:()=>void, enabled=true) {
  const decide=useDecision()
  const { current, update, flush, processing: processingRef, setItems } = book
  const [style, setStyle] = useState<Style>('智能整理')
  const key = 'notes.auto.' + owner
  const [fallback, setFallback] = useState(true)
  const stored = useStoredString(key)
  const auto = available && (stored === null ? fallback : stored === 'on')
  function setAuto(enabled: boolean) {
    setFallback(enabled)
    try { localStorage.setItem(key, enabled ? 'on' : 'off'); notifyStorageChange() } catch { /* Session only. */ }
  }
  const [pinned, setPinned] = useState(false)
  const [pending, setPending] = useState(initial)
  const [receipts, setReceipts] = useState<Receipt[]>([])
  const [progress, setProgress] = useState('')
  const [waiting, setWaiting] = useState(0)
  const [writing, setWriting] = useState(false)
  const [warning, warn] = useState('')
  const [drag, setDrag] = useState(false)
  const queue = useRef<Job[]>([])
  const uploads = useRef<Promise<unknown>>(Promise.resolve())
  const previous = useRef<{ id: string; time: number } | null>(null)
  const controller = useRef<AbortController | null>(null)
  useEffect(() => () => { controller.current?.abort() }, [])

  function report(item: Receipt) {
    setReceipts(list => [item, ...list].slice(0, 12))
  }

  function remember(item: Pending) {
    setPending(list => [...list.filter(n => n.id !== item.id), item])
  }

  // Upload independently of inference so a long analysis cannot strand later screenshots in memory.
  function stage(file: File, imageId: string) {
    const task = uploads.current.then(async (): Promise<Stage> => {
      try {
        const image = await original(file)
        return await request<Stage>('/inbox', { owner, imageId, type: 'stage', image })
      } catch (err) { return { error: message(err) } }
    })
    uploads.current = task
    return task
  }

  async function apply(imageId: string, target: string | null, manual = false, keep = false) {
    setWriting(true)
    try {
      await flush()
      const { revision, folder, id } = current.current
      if (keep) target = id || null
      const { entry, note } = await request<{ entry: Entry; note: Saved }>('/inbox', {
        owner, type: keep ? 'keep' : 'apply', imageId, target, manual, revision, folder,
      })
      setPending(list => list.filter(item => item.id !== imageId))
      setItems(list => [{...entry,cover:note.images[0],revision:note.revision,tags:list.find(n=>n.id===note.id)?.tags}, ...list.filter(n => n.id !== note.id)])
      if (!current.current.id || current.current.id === entry.id) show(note)
      previous.current = { id: entry.id, time: Date.now() }
      report({ id: entry.id, title: entry.title, outcome: keep ? '已保存原图' : target ? '已合并' : '已新建' })
    } catch (err) { warn(message(err)) }
    finally { setWriting(false) }
  }

  async function discard(imageId: string) {
    if (!await decide({title:'移除待确认截图？',detail:'已归档的笔记和原图会保留。',action:'移除',danger:true})) return
    try {
      await request('/inbox', { owner, type: 'discard', imageId })
      setPending(list => list.filter(item => item.id !== imageId))
    } catch (err) { warn(message(err)) }
  }

  async function route(job: Job, signal: AbortSignal) {
    const { imageId } = job
    if (job.staged) {
      setProgress('收集截图…')
      const { duplicate, pending: item, error } = await job.staged
      if (error) throw new Error(error)
      if (duplicate) {
        report({ ...duplicate, outcome: '重复，已跳过' })
        previous.current = { id: duplicate.id, time: Date.now() }
        return
      }
      if (!item) throw new Error('截图未保存，请重新上传。')
      if (item.id !== imageId) {
        report({ id: '', title: '同一张截图已收集', outcome: '重复，已跳过' })
        return
      }
      remember(item)
    }
    if (job.mode === 'save') return apply(imageId, null, false, true)
    await flush()
    const id = current.current.id || null
    const last = !pinned && previous.current && Date.now() - previous.current.time < 5 * 60_000 ? previous.current.id : null
    setProgress('正在分析图 ' + imageId.slice(0, 4).toUpperCase() + '…')
    const plan = await request<Plan>('/analyze', { inbox: true, owner, imageId, id, last, pinned, style }, signal)
    remember({ id: imageId, plan })
    if (plan.action === 'new' || plan.action === 'merge') await apply(imageId, plan.target)
  }

  async function processImage(job: Job, signal: AbortSignal) {
    const { imageId, mode } = job
    if (mode === 'route' || mode === 'save') return route(job, signal)
    if (!editor || editor.isDestroyed) return
    const id = current.current.id
    const ref = imageId.slice(0, 4).toUpperCase()
    if (mode === 'ocr') {
      setProgress('正在本地识别…')
      const { recognize } = await import('@/features/questions/ocr')
      const result = await recognize({ q: [imageUrl(id, imageId)], a: [] }, signal, setProgress)
      if (!result.q) throw new Error('未识别到文字，请查看原图。')
      if (!editor.isDestroyed) editor.commands.insertContentAt(editor.state.doc.content.size,
        [{ type: 'paragraph', content: [{ type: 'text', text: '原文识别 · 图 ' + ref + '　' + result.q }] }], { updateSelection: false })
    } else {
      setProgress('正在分析图 ' + ref + '…')
      const context = (current.current.title + '\n' + editor.getText().slice(-2700)).slice(0, 3000)
      const a = await request<Analysis>('/analyze', { owner, id, imageId, context, style }, signal)
      if (editor.isDestroyed || signal.aborted || id !== current.current.id) return
      const next = mergeDraft(current.current, a, imageId)
      editor.commands.setContent(next.body, { emitUpdate: false })
      update(next)
    }
    await flush()
  }

  async function enqueue(jobs: Job[]) {
    if (locked || !jobs.length) return
    if (processingRef.current + jobs.length > 12) { warn('一次最多排队处理 12 张截图。'); return }
    for (const job of jobs) {
      if (job.file) job.staged = stage(job.file, job.imageId)
      queue.current.push(job)
    }
    processingRef.current += jobs.length
    setWaiting(processingRef.current)
    if (controller.current) return
    warn('')
    setReceipts([])
    const active = new AbortController()
    controller.current = active
    while (queue.current.length && !active.signal.aborted) {
      const next = queue.current.shift()!
      try { await processImage(next, active.signal) }
      catch (err) { if (!active.signal.aborted) warn(message(err)) }
      processingRef.current--
      setWaiting(processingRef.current)
    }
    controller.current = null
    setProgress('')
  }

  function receive(files: File[]) {
    if(files.length && !locked) onReceive()
    void enqueue(files.map(file => ({ file, imageId: crypto.randomUUID(), mode: auto ? 'route' : 'save' })))
  }
  const accept = useEffectEvent((files: File[]) => receive(files))
  useEffect(() => {
    if (!enabled) return
    function paste(e: ClipboardEvent) {
      const files = Array.from(e.clipboardData?.files ?? []).filter(file => file.type.startsWith('image/'))
      if (!files.length || document.querySelector('dialog[open]')) return
      e.preventDefault()
      e.stopPropagation()
      accept(files)
    }
    function dragOver(e: DragEvent) {
      if (e.dataTransfer?.types.includes('Files')) { e.preventDefault(); setDrag(true) }
    }
    function drop(e: DragEvent) {
      setDrag(false)
      const files = Array.from(e.dataTransfer?.files ?? [])
      if (!files.length) return
      e.preventDefault()
      e.stopPropagation()
      if (!document.querySelector('dialog[open]')) accept(files)
    }
    function leave(e: DragEvent) { if (!e.relatedTarget) setDrag(false) }
    document.addEventListener('paste', paste, true)
    document.addEventListener('dragover', dragOver)
    document.addEventListener('dragleave', leave)
    document.addEventListener('drop', drop, true)
    return () => {
      document.removeEventListener('paste', paste, true)
      document.removeEventListener('dragover', dragOver)
      document.removeEventListener('dragleave', leave)
      document.removeEventListener('drop', drop, true)
    }
  }, [enabled])
  return { available, pending, receipts, apply, discard, writing, waiting, pinned, setPinned, style, setStyle, auto, setAuto, progress, warning, warn, receive, enqueue, drag }
}
