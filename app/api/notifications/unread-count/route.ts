import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getUnreadNotificationCount } from '@/lib/db'

export const dynamic = 'force-dynamic'

const read = api('notifications.count', () => ({ getUnreadNotificationCount }))
export const GET = (request: NextRequest) => read(request)
