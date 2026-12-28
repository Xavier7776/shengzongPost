'use client'
// app/skills/SkillTrendingSwitch.tsx
import { useRouter, useSearchParams } from 'next/navigation'
import { Panel } from '@/shared/rust/Panel'
import { Wrench, BarChart3 } from 'lucide-react'

interface SkillTrendingSwitchProps {
  view: string
  trendingTab: string
}

export default function SkillTrendingSwitch({ view, trendingTab }: SkillTrendingSwitchProps) {
  const router = useRouter()
  const searchParams = useSearchParams()

  const setView = (v: string) => {
    const params = new URLSearchParams(searchParams.toString())
    params.set('view', v)
    params.delete('page')
    router.push(`/skills?${params.toString()}`)
  }

  return <Panel view="ui.discovery" state={{ group: 'main', active: view }} onAction={setView} slots={{
    skills: <Wrench className="w-4 h-4" />, trending: <BarChart3 className="w-4 h-4" />,
  }} />
}
