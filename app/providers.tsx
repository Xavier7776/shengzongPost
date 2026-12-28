'use client'

import DeskSession from '@/features/desk/DeskSession'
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
      <DeskSession />
      <PointsToastProvider>
        <CursorGlow />
        <CursorFollower />
        <AnalyticsTracker />
        {children}
      </PointsToastProvider>
    </SessionProvider>
  )
}
