'use client'

import { useState } from 'react'
import { ArrowLeft, MessageCircle, FileText, Coins, Bell, CheckCheck, Loader2, Inbox } from 'lucide-react'
import type { Notification } from '@/lib/db'
import { Panel } from '@/shared/rust/Panel'
import { panels } from '@/shared/rust/panels'

const icons = {
  back: <ArrowLeft className="w-3.5 h-3.5" />,
  comment: <MessageCircle className="w-5 h-5 text-blue-600" />,
  article: <FileText className="w-5 h-5 text-violet-600" />,
  points: <Coins className="w-5 h-5 text-amber-600" />,
  bell: <Bell className="w-5 h-5 text-gray-600" />,
  check: <CheckCheck className="w-3.5 h-3.5" />,
  saving: <Loader2 className="w-3.5 h-3.5 animate-spin" />,
  spinner: <Loader2 className="w-4 h-4 animate-spin" />,
  inbox: <Inbox className="w-7 h-7 text-gray-300" />,
}
type Action = { kind: 'one' | 'all' | 'load'; url: string; body?: { notification_id: string } }
const dateLabel = new Intl.DateTimeFormat('zh-CN', { month: 'short', day: 'numeric' })

export default function NotificationClient({ initialNotifications }: { initialNotifications: Notification[] }) {
  const [items, setItems] = useState(initialNotifications)
  const [loading, setLoading] = useState(false)
  const [saving, setSaving] = useState(false)
  const [more, setMore] = useState(initialNotifications.length >= 20)

  async function act(id: string) {
    const { kind, url, body } = panels<Action>('notifications.action', { id, count: items.length })
    if ((kind === 'load' && loading) || (kind === 'all' && saving)) return
    if (kind === 'load') setLoading(true)
    else {
      if (kind === 'all') setSaving(true)
      setItems(prev => prev.map(n => kind === 'all' || n.id === id ? { ...n, is_read: true } : n))
    }
    try {
      if (kind === 'load') {
        const res = await fetch(url)
        if (!res.ok) throw Error('加载失败')
        const next: Notification[] = (await res.json()).notifications ?? []
        setItems(prev => [...prev, ...next])
        setMore(next.length >= 20)
      } else {
        await fetch(url, body ? {
          method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body),
        } : { method: 'POST' })
      }
    } catch (err) {
      console.error('[notifications]', err)
    } finally {
      if (kind === 'load') setLoading(false)
      if (kind === 'all') setSaving(false)
    }
  }

  const now = new Date().getTime()
  const rows = items.map(({ id, type, title, content, is_read, link, created_at }) => {
    const date = new Date(created_at)
    const age = Math.floor((now - date.getTime()) / 1000)
    return { id, type, title, content, is_read, link, age, date: Number.isFinite(age) ? dateLabel.format(date) : '' }
  })
  return <Panel view="ui.notifications" state={{ rows, saving, loading, more }} slots={icons} onAction={act} />
}
