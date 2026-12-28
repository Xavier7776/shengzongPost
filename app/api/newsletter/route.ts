import { api } from '@/lib/rust-api'
import { subscribeNewsletter } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

export const dynamic = 'force-dynamic'

const write = api('newsletter', () => ({ subscribeNewsletter }))
export const POST = withWriteGuard(request => write(request), { maxBytes: 4 * 1024 })
