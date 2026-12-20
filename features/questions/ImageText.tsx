import { useEffect, useState } from 'react'
import { ScanText } from 'lucide-react'
import { recognize } from './ocr'
import type { Images } from './model'
import s from './bank.module.css'

type Text = { q: string; a: string }
type Props = {
  images: Images
  auto: boolean
  toggle: (enabled: boolean) => void
  accept: (text: Text, remove: boolean) => boolean
}

export default function ImageText({ images, auto, toggle, accept }: Props) {
  const [status, setStatus] = useState('正在准备文字识别…')
  const [raw, setRaw] = useState<Text>()
  const [formatted, setFormatted] = useState<Text>()
  const [error, setError] = useState('')
  const [retry, setRetry] = useState(0)
  const [remove, setRemove] = useState(false)
  const [original, setOriginal] = useState(false)

  useEffect(() => {
    const task = new AbortController()
    const timer = setTimeout(() => {
      task.abort()
      setStatus('')
      setError('识别超时，可重试或直接使用配图。')
    }, 90000)
    const start = setTimeout(async () => {
      try {
        const result = await recognize(images, task.signal, setStatus)
        if (task.signal.aborted) return
        if (result.q || result.a) setRaw(result)
        else setError('没有识别到文字，可保留配图或换一张清晰的截图。')
      } catch {
        if (!task.signal.aborted) setError('文字识别失败，可重试或直接使用配图。')
      } finally {
        clearTimeout(timer)
        if (!task.signal.aborted) setStatus('')
      }
    }, 250)
    return () => { clearTimeout(start); clearTimeout(timer); task.abort() }
  }, [images, retry])

  useEffect(() => {
    if (!raw || !auto || formatted) return
    const task = new AbortController()
    const run = async () => {
      try {
        const response = await fetch('/api/admin/questions/format', {
          method: 'POST', headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(raw), signal: task.signal,
        })
        const result = await response.json()
        if (!response.ok) throw new Error(result.error || '排版失败，请重试。')
        if (!task.signal.aborted) setFormatted(result)
      } catch (e) {
        if (!task.signal.aborted) setError(e instanceof Error ? e.message : '排版失败，可使用原文。')
      }
    }
    void run()
    return () => task.abort()
  }, [raw, auto, formatted])

  const formatting = raw && auto && !formatted && !error
  const display = auto && formatted && !original ? formatted : raw
  return <section className={s.ocr} aria-label="图片文字识别">
    <div className="flex flex-wrap items-center justify-between gap-2">
      <strong className="flex items-center gap-2"><ScanText />{formatting ? 'AI 排版中…' : status || (auto && formatted && !original ? '排版预览' : '图片识别')}</strong>
      <label><input type="checkbox" checked={auto} onChange={e => {
        toggle(e.target.checked)
        if (raw) setError('')
        setOriginal(false)
      }} />自动 AI 排版</label>
    </div>
    <div className="mt-2 text-slate-600">本地识别中英文。开启后仅将识别文字发送给 OpenCode Go。</div>
    {error && <div role="alert">{error}
      {!raw && <button type="button" onClick={() => {
        setError(''); setStatus('正在准备文字识别…'); setRetry(n => n + 1)
      }}>重试</button>}
    </div>}
    {display && <>
      <div className="mt-2 max-h-44 overflow-auto whitespace-pre-wrap break-words rounded-md bg-white p-3 text-sm text-slate-800">
        {display.q && <div><b>题目</b>{'\n'}{display.q}</div>}
        {display.a && <div><b>答案</b>{'\n'}{display.a}</div>}
      </div>
      <div className="mt-1 flex flex-wrap items-center gap-2">
        <label><input type="checkbox" checked={remove} onChange={e => setRemove(e.target.checked)} />移除本批配图</label>
        {auto && formatted && <button type="button" onClick={() => setOriginal(!original)}>{original ? '查看排版' : '对照原文'}</button>}
        <button type="button" className="!text-blue-700" onClick={() => {
          accept(display, remove)
        }}>{display === raw ? '填入原文' : '采用排版'}</button>
      </div>
    </>}
  </section>
}
