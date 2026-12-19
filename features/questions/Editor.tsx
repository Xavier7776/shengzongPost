'use client'

import { useEffect, useRef, useState } from 'react'
import { ClipboardPaste, ImagePlus, X } from 'lucide-react'
import { appendImages, clipboardImages, useImageInput } from './images'
import { parseDraft, type Draft, type Images } from './model'
import { button, control, primary } from '@/features/study-records/RecordEditor'
import s from './bank.module.css'

interface Props {
  initial: Draft
  editing: boolean
  fromImage: boolean
  projects: string[]
  categories: string[]
  close: () => void
  submit: (draft: Draft, again: boolean) => Promise<void>
}

export default function Editor({ initial, editing, fromImage, projects, categories, close, submit }: Props) {
  const dialog = useRef<HTMLDialogElement>(null)
  const [draft, setDraft] = useState(initial)
  const [busy, setBusy] = useState(false)
  const [active, setActive] = useState<keyof Images>('q')
  const over = useImageInput(true, active, attach)
  const [error, setError] = useState('')
  useEffect(() => {
    const el = dialog.current!
    el.showModal()
    el.querySelector('textarea')?.focus()
    return () => el.close()
  }, [])

  function cancel() {
    if (!busy && ((!fromImage && JSON.stringify(initial) === JSON.stringify(draft)) || window.confirm('放弃未保存的内容？'))) close()
  }
  async function attach(side: keyof Images, input: File[] | Promise<File[]>) {
    if (busy) return
    setError('')
    setBusy(true)
    try {
      const files = await input
      if (!files.length) return
      const images = await appendImages(draft.images, side, files)
      setDraft(previous => ({ ...previous, images }))
      setActive(side)
      requestAnimationFrame(() => dialog.current?.querySelector<HTMLTextAreaElement>('textarea#' + side)?.focus())
    } catch (e) { setError(e instanceof Error ? e.message : '无法读取图片。') }
    finally { setBusy(false) }
  }

  return <dialog className={s.editor} ref={dialog} aria-labelledby="editor-title" onCancel={e => { e.preventDefault(); cancel() }}>
    <form onKeyDown={e => {
      if (e.key === 'Enter' && (e.ctrlKey || e.metaKey) && !e.nativeEvent.isComposing) {
        e.preventDefault()
        e.currentTarget.requestSubmit()
      }
    }} onSubmit={async e => {
      e.preventDefault()
      if (busy) return
      const item = parseDraft(draft)
      if (!item) return setError('题目和答案都需要文字或图片。')
      const again = (e.nativeEvent as SubmitEvent).submitter?.id === 'again'
      setBusy(true)
      try { await submit(item, again) }
      catch (err) { setError(err instanceof Error ? err.message : '保存失败，请重试。') }
      finally { setBusy(false) }
    }}>
      <header><h2 id="editor-title">{editing ? '编辑题目' : '添加题目'}</h2>
        <button type="button" onClick={cancel} aria-label="关闭"><X /></button></header>
      <fieldset disabled={busy}>
        {(['q', 'a'] as const).map(side => {
          const label = side === 'q' ? '题目' : '答案'
          return <div key={side} data-side={side} className={s.imageField} data-over={over === side}
            onFocus={() => setActive(side)} onPointerDown={() => setActive(side)}>
            <div className={s.formLabel}><label htmlFor={side}>{label}</label>
              <button type="button" aria-label={label + '从剪贴板粘贴'} onClick={() => attach(side, clipboardImages())}>
                <ClipboardPaste />粘贴图片</button>
              <button type="button" aria-label={label + '插入图片'} onClick={() => document.getElementById(side + '-files')?.click()}>
                <ImagePlus />插入图片</button>
              <input id={side + '-files'} hidden type="file" multiple accept="image/jpeg,image/png,image/webp"
                onChange={e => { void attach(side, Array.from(e.target.files ?? [])); e.target.value = '' }} />
            </div>
            <textarea className={control} id={side} rows={side === 'q' ? 2 : 4} maxLength={side === 'q' ? 8000 : 32000}
              value={draft[side]} onChange={e => setDraft({ ...draft, [side]: e.target.value })}
              placeholder={over === side ? '松开即可插入图片' : `输入${label}，或拖入、粘贴图片`} />
            {draft.images[side].length > 0 && <div className={s.thumbs}>
              {draft.images[side].map((url, i) => <button key={i} type="button"
                aria-label={`移除${label}配图 ${i + 1}`} onClick={() => setDraft({ ...draft, images: {
                  ...draft.images, [side]: draft.images[side].filter((_, n) => n !== i),
                } })}>
                {/* eslint-disable-next-line @next/next/no-img-element -- local data URI */}
                <img src={url} alt={label + '配图'} /><X size={16} />
              </button>)}
            </div>}
          </div>
        })}
        <div className={s.fields}>
          <label>归属项目<input className={control} maxLength={80} list="project-options" placeholder="选择或新建项目" value={draft.project}
            onChange={e => setDraft({ ...draft, project: e.target.value })} /></label>
          <datalist id="project-options">{projects.map(name => <option key={name}>{name}</option>)}</datalist>
          <label>分类<input className={control} maxLength={50} list="category-options" placeholder="选择或新建分类" value={draft.c}
            onChange={e => setDraft({ ...draft, c: e.target.value })} /></label>
          <datalist id="category-options">{categories.map(name => <option key={name}>{name}</option>)}</datalist>
        </div>
        {error ? <p role="alert">{error}</p> : <p>仅本人可见 · 每题限 8 张图，压缩后共 2.7 MB 以内</p>}
        <footer>
          <button type="button" onClick={cancel}>取消</button>
          {!editing && <button className={button + ' !min-h-10'} type="submit" id="again">保存并继续</button>}
          <button className={primary + ' !min-h-10'} type="submit">保存</button>
        </footer>
      </fieldset>
    </form>
  </dialog>
}
