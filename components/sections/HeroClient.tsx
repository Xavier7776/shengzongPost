'use client'

// components/sections/HeroClient.tsx
import { useState, useEffect, useCallback, useMemo } from 'react'
import { View } from '@/shared/rust/View'
import { web } from '@/shared/rust/web'
import { ArrowRight, ChevronLeft, ChevronRight, NotebookPen } from 'lucide-react'

function slideImageProps(src: string) {
  let variant: (width: number) => string
  if (src.startsWith('https://images.unsplash.com/')) {
    variant = width => {
      const url = new URL(src)
      url.searchParams.set('w', String(width))
      url.searchParams.set('auto', 'format')
      return url.href
    }
  } else if (/^https:\/\/res\.cloudinary\.com\/[\w-]+\/image\/upload\/v\d+\//.test(src)) {
    variant = width => src.replace('/image/upload/', `/image/upload/c_limit,w_${width},f_auto,q_auto/`)
  } else {
    return { src }
  }
  return {
    src: variant(1152),
    srcSet: [480, 768, 1152, 1600, 2208].map(width => `${variant(width)} ${width}w`).join(', '),
    sizes: '(max-width: 1152px) calc(100vw - 48px), 1104px',
  }
}

interface Slide {
  img: string
  title: string
  subtitle: string
}

export default function HeroClient({ slides }: { slides: Slide[] }) {
  const [state, setState] = useState({ current: 0, paused: false })
  const images = useMemo(() => {
    const list = slides.length ? slides : [{
      img: 'https://images.unsplash.com/photo-1451187580459-43490279c0fa?auto=format&fit=crop&q=80&w=2000',
      title: '探索 AI 前沿',
      subtitle: '从 Transformer 到 Agent，记录深度学习领域的思考与实践。',
    }]
    return list.map(({ title, subtitle, img }) => ({ title, subtitle, ...slideImageProps(img) }))
  }, [slides])
  const count = images.length
  const act = useCallback((action: string) => {
    setState(previous => web<typeof previous>('hero.action', { ...previous, action, count }))
  }, [count])

  useEffect(() => {
    if (count <= 1 || state.paused || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return
    const timer = setInterval(() => act('next'), 5000)
    return () => clearInterval(timer)
  }, [count, act, state.paused])

  return <View view="ui.hero" state={{ ...state, slides: images }} onAction={act} slots={{
    arrow: <ArrowRight className="w-4 h-4 group-hover:translate-x-1 transition-transform" />,
    pen: <NotebookPen aria-hidden="true" className="size-4" />,
    left: <ChevronLeft className="w-5 h-5 text-gray-700" />,
    right: <ChevronRight className="w-5 h-5 text-gray-700" />,
  }} />
}
