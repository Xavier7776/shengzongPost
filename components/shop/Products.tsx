'use client'

import { useJsonResource } from '@/shared/use-json-resource'
import { useEffect, useRef, useState, type ReactNode } from 'react'
import { Star, Sparkles, Crown, Gem, Shield, Check } from 'lucide-react'
import { Panel } from '@/shared/rust/Panel'
import { panels } from '@/shared/rust/panels'

type Product = { id: number; name: string; description: string | null; rarity: string; price: number }
type Catalog<T> = { frames?: T[]; effects?: T[]; points: number; purchased: number[]; equippedFrameId?: number | null; equippedEffectId?: number | null }
type Action = { url: string; busy: number; body: Record<string, number | null>; success: string; failure: string } & (
  | { event: string; equipped: number | null }
  | { refresh: boolean; price: number; next: string | null }
)
const badge = 'w-4 h-4 text-white'
const icons = {
  balance: <Star className="w-7 h-7 fill-amber-400 text-amber-400" />,
  star: <Star className="w-3.5 h-3.5 fill-amber-400 text-amber-400" />,
  check: <Check className="w-3 h-3" />,
  common: <Shield className={badge} />,
  rare: <Sparkles className={badge} />,
  epic: <Crown className={badge} />,
  legendary: <Gem className={badge} />,
}

export default function Products<T extends Product>({ tab, preview }: {
  tab: 'frames' | 'cursors'; preview: (item: T) => ReactNode
}) {
  const { data, setData, loading, reload } = useJsonResource<Catalog<T> | null>('/api/shop/' + tab, null)
  const items = tab === 'frames' ? data?.frames : data?.effects
  const equipped = tab === 'frames' ? data?.equippedFrameId : data?.equippedEffectId
  const [busy, setBusy] = useState<number | null>(null)
  const [msg, setMsg] = useState<{ type: 'ok' | 'err'; text: string } | null>(null)
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  useEffect(() => {
    const refresh = () => { if (document.visibilityState === 'visible') reload() }
    if (tab === 'frames') document.addEventListener('visibilitychange', refresh)
    return () => {
      clearTimeout(timer.current)
      document.removeEventListener('visibilitychange', refresh)
    }
  }, [reload, tab])

  function flash(type: 'ok' | 'err', text: string) {
    setMsg({ type, text })
    clearTimeout(timer.current)
    timer.current = setTimeout(() => setMsg(null), 3000)
  }

  const rows = items?.map(({ id, name, description, price, rarity }) => ({ id, name, description, price, rarity }))
  async function act(action: string) {
    try {
      // A cursor purchase also equips the item. Rust supplies both requests.
      const command = panels<Action>('shop.action', { tab, action, rows })
      setBusy(command.busy)
      const res = await fetch(command.url, {
        method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(command.body),
      })
      const result = await res.json()
      if (!res.ok) return flash('err', result.error ?? command.failure)
      flash('ok', command.success)
      if ('event' in command) {
        setData(prev => prev && { ...prev, [tab === 'frames' ? 'equippedFrameId' : 'equippedEffectId']: command.equipped })
        window.dispatchEvent(new CustomEvent(command.event, { detail: command.body }))
      } else if (command.refresh) {
        reload()
      } else {
        setData(prev => prev && {
          ...prev, purchased: [...prev.purchased, command.busy],
          points: typeof result.remainingPoints === 'number' ? result.remainingPoints : prev.points - command.price,
        })
        if (command.next) await act(command.next)
      }
    } catch {
      flash('err', '网络错误')
    } finally {
      setBusy(null)
    }
  }

  const slots: Record<string, ReactNode> = { ...icons }
  for (const item of items ?? []) slots['preview' + item.id] = preview(item)
  return <Panel view="ui.products" onAction={act} slots={slots} state={{
    tab, rows, msg, busy, loading: loading && !data, purchased: data?.purchased, equipped,
    points: data?.points, balance: data?.points.toLocaleString(),
  }} />
}
