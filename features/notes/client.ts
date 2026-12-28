import { useEffect, useRef, useState } from 'react'
import { remember } from '../desk/cache'
import type { Entry, Saved } from './model'
import { maxImageChars } from '@/features/questions/model'

export const api = '/api/admin/notes'
export const imageUrl = (id: string, imageId: string) => api + '?id=' + id + '&imageId=' + imageId
export const thumbnailUrl = (id:string,imageId:string) => imageUrl(id,imageId)+'&thumbnail=1'
export const message = (err: unknown) => err instanceof Error ? err.message : '网络异常，请重试。'

export async function request<T>(path: string, data?: object, signal?: AbortSignal): Promise<T> {
  const res = await fetch(api + path, {
    cache: 'no-store', signal, ...(data && { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(data) }),
  })
  return readResponse<T>(res)
}

export async function readResponse<T>(res:Response):Promise<T> {
  const value = await res.json().catch(() => null)
  if (!res.ok || value === null) throw new Error(value?.error || '请求失败，请重试。')
  return value
}

export async function original(file: File) {
  if (!/^image\/(png|jpeg|webp)$/.test(file.type) || file.size > (maxImageChars - 30) * 0.75)
    throw new Error('请选择 2.5 MB 以内的 PNG、JPEG 或 WebP 截图。')
  return new Promise<string>((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(String(reader.result))
    reader.onerror = () => reject(new Error('无法读取截图。'))
    reader.readAsDataURL(file)
  })
}

// One writer per open document. Edits made during an in-flight save use its returned revision.
export function useNotebook(owner: number, entries: Entry[], initial: Saved) {
  const [items, setItems] = useState(entries)
  const [note, setNote] = useState(initial)
  const [status, setStatus] = useState(initial.revision ? '已保存' : '新笔记')
  const [error, setError] = useState('')
  const current = useRef(initial)
  const pending = useRef<Promise<void> | null>(null)
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  const dirty = useRef(false)
  const processing = useRef(0)

  function flush(): Promise<void> {
    clearTimeout(timer.current)
    if (pending.current) return pending.current
    if (!dirty.current) return Promise.resolve()
    setStatus('保存中…')
    setError('')
    async function drain() {
      while (dirty.current) {
        const snapshot = current.current
        const { id, revision, title, folder, body, quiz } = snapshot
        const row = await request<{ revision: number; updated: string }>('', {
          owner, id, revision, type: 'save', draft: { title, folder, body, quiz },
        })
        if (owner > 0) void remember(owner, 'note:' + id, { ...snapshot, revision: row.revision })
        dirty.current = snapshot !== current.current
        current.current = { ...current.current, revision: row.revision }
        setNote(current.current)
        setItems(list => [{ id, title, folder, cover:snapshot.images[0], tags:list.find(n=>n.id===id)?.tags, revision:row.revision,updated: row.updated }, ...list.filter(n => n.id !== id)])
      }
      setStatus('已保存')
    }
    pending.current = drain().catch(err => {
      setStatus('未保存')
      setError(message(err))
      throw err
    }).finally(() => { pending.current = null })
    return pending.current
  }

  function update(patch: Partial<Saved>) {
    const next = { ...current.current, ...patch }
    if (!next.id) next.id = crypto.randomUUID()
    current.current = next
    dirty.current = true
    setNote(next)
    setStatus('待保存')
    clearTimeout(timer.current)
    timer.current = setTimeout(() => { void flush().catch(() => {}) }, 650)
  }

  function open(next: Saved) {
    current.current = next
    setNote(next)
    setError('')
    setStatus(next.revision ? '已保存' : '新笔记')
  }

  useEffect(() => {
    function leaving(event: BeforeUnloadEvent) {
      if (dirty.current || processing.current) {
        event.preventDefault()
        event.returnValue = true
      }
    }
    window.addEventListener('beforeunload', leaving)
    return () => {
      window.removeEventListener('beforeunload', leaving)
      // Let the debounced save finish even if the user leaves via client navigation.
    }
  }, [])

  return { note, items, setItems, current, processing, status, error, flush, update, open }
}
