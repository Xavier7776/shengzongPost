'use client'

import Link, { useLinkStatus } from 'next/link'
import { useState, type ComponentProps } from 'react'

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

// Only warm the selected destination. Leave private study data behind its loading boundary.
export default function IntentLink({ href, children, className, ...props }: Props) {
  const [intent, setIntent] = useState(false)
  const prepare = () => setIntent(true)
  const reset = () => setIntent(false)
  return (
    <Link {...props} href={href} className={`relative ${className ?? ''}`}
      prefetch={!intent ? false : href === '/study' ? null : true}
      onPointerEnter={prepare} onFocus={prepare} onPointerLeave={reset} onBlur={reset}>
      {children}
      <PendingMark />
    </Link>
  )
}
