import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getNotifications, markNotificationAsRead } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

export const dynamic = 'force-dynamic'

const read = api('notifications.list', () => ({ getNotifications }))
export const GET = (request: NextRequest) => read(request)
const write = api('notifications.read', () => ({ markNotificationAsRead }))
export const POST = withWriteGuard(request => write(request))
