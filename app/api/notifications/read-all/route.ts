import { api } from '@/lib/rust-api'
import { markAllNotificationsAsRead } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

export const dynamic = 'force-dynamic'

const write = api('notifications.all', () => ({ markAllNotificationsAsRead }))
export const POST = withWriteGuard(request => write(request))
