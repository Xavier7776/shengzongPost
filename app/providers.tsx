'use client'

import CursorGlow from '@/components/ui/CursorGlow'
import CursorFollower from '@/components/ui/CursorFollower'
import AnalyticsTracker from '@/components/AnalyticsTracker'
import { usePathname } from 'next/navigation'
import { SessionProvider } from 'next-auth/react'
import { PointsToastProvider } from '@/components/ui/PointsToast'

export default function Providers({ children }: { children: React.ReactNode }) {
  const pathname = usePathname()
  if (pathname === '/notes') return <>{children}</>
  return (
    <SessionProvider refetchOnWindowFocus={true}>
      <PointsToastProvider>
        <CursorGlow />
        <CursorFollower />
        <AnalyticsTracker />
        {children}
      </PointsToastProvider>
    </SessionProvider>
  )
}
