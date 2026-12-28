'use client'
// components/layout/SiteShell.tsx
import { useEffect, useState, useRef } from 'react'
import { usePathname } from 'next/navigation'
import { View } from '@/shared/rust/View'
import dynamic from 'next/dynamic'
import Navbar from '@/components/layout/Navbar'
import BackToTop from '@/components/ui/BackToTop'

const FOOTER_PLACEHOLDER_H = 'calc((min(100vw, 1600px) + 40px) / 3.83228)'

const DistortionEffect = dynamic(() => import('@/components/sections/DistortionEffect'), {
  ssr: false,
  loading: () => <div style={{ height: FOOTER_PLACEHOLDER_H, opacity: 0 }} />,
})

export default function SiteShell({ children }: { children: React.ReactNode }) {
  const pathname = usePathname()
  const sentinelRef = useRef<HTMLDivElement>(null)
  const [footerPath, setFooterPath] = useState<string | null>(null)
  const showFooter = footerPath === pathname

  useEffect(() => {
    const el = sentinelRef.current
    if (!el) return

    const observer = new IntersectionObserver(
      ([entry]) => {
        if (entry.isIntersecting) {
          setFooterPath(pathname)
          observer.disconnect()
        }
      },
      { rootMargin: '200px 0px' } // 提前 200px 触发，避免用户看到空白
    )
    observer.observe(el)
    return () => observer.disconnect()
  }, [pathname])

  return <View view="ui.shell" state={pathname} slots={{
    page: children,
    nav: <Navbar />,
    sentinel: <div ref={sentinelRef} style={{ height: 1 }} aria-hidden />,
    footer: showFooter ? <DistortionEffect /> : <div style={{ height: FOOTER_PLACEHOLDER_H }} aria-hidden />,
    top: <BackToTop />,
  }} />
}
