'use client'

import { web } from '@/shared/rust/web'
import { useEffect } from 'react'
import { useRouter } from 'next/navigation'

interface KeyboardShortcutsProps {
  prevSlug?: string | null
  nextSlug?: string | null
}

export default function KeyboardShortcuts({ prevSlug, nextSlug }: KeyboardShortcutsProps) {
  const router = useRouter()

  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement
      const action = web<string | null>('reader.key', {
        key: e.key, tag: target.tagName, editing: target.isContentEditable, prevSlug, nextSlug,
      })
      if (!action) return
      e.preventDefault()
      if (action === 'top') window.scrollTo({ top: 0, behavior: 'smooth' })
      else router.push(action)
    }

    window.addEventListener('keydown', handler)
    return () => window.removeEventListener('keydown', handler)
  }, [prevSlug, nextSlug, router])

  return null
}
