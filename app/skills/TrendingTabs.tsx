'use client'
// app/skills/TrendingTabs.tsx
import { useSearchParams, useRouter } from 'next/navigation'
import { Panel } from '@/shared/rust/Panel'
import { Flame, Calendar, TrendingUp, Microscope } from 'lucide-react'


export default function TrendingTabs() {
  const searchParams = useSearchParams()
  const router = useRouter()
  const currentTab = (searchParams.get('trending_tab') || 'daily') as string

  const setTab = (tab: string) => {
    const params = new URLSearchParams(searchParams.toString())
    params.set('trending_tab', tab)
    router.push(`/skills?${params.toString()}`)
  }

  return <Panel view="ui.discovery" state={{ group: 'period', active: currentTab }} onAction={setTab} slots={{
    daily: <Flame className="w-3.5 h-3.5" />,
    weekly: <Calendar className="w-3.5 h-3.5" />,
    growth: <TrendingUp className="w-3.5 h-3.5" />,
    research: <Microscope className="w-3.5 h-3.5" />,
  }} />
}
