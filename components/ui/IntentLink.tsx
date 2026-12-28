'use client'

import Link, { useLinkStatus } from 'next/link'
import { useState, type ComponentProps } from 'react'
import { useHydrated } from '@/shared/browser-state'
import { canPrefetch } from '@/shared/prefetch'

function PendingMark() {
  const { pending } = useLinkStatus()
  return pending ? (
    <span role="status" className="absolute inset-x-0 bottom-0 h-0.5 rounded-full bg-sky-500">
      <span className="sr-only">正在打开…</span>
    </span>
  ) : null
}

type Props = Pick<ComponentProps<'a'>, 'children' | 'className' | 'title' | 'aria-current' | 'aria-label' | 'onClick'> & {
  href: string
}

// Only public destinations may be fully prefetched. Next schedules visible links
// and deduplicates the same destination in the header, drawer and hero.
const publicRoutes = new Set(['/', '/blog', '/skills', '/work', '/projects', '/search', '/notes', '/study', '/login'])

export default function IntentLink({ href, children, className, ...props }: Props) {
  const [intent, setIntent] = useState(false)
  const automatic = useHydrated() && canPrefetch()
  const ready = intent || automatic
  const prepare = () => setIntent(true)
  const reset = () => setIntent(false)
  return (
    <Link {...props} href={href} className={`relative ${className ?? ''}`}
      prefetch={!ready ? false : publicRoutes.has(href) ? true : null}
      onPointerEnter={prepare} onFocus={prepare} onPointerLeave={reset} onBlur={reset}>
      {children}
      <PendingMark />
    </Link>
  )
}
