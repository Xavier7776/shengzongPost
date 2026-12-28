import { api } from '@/lib/rust-api'
import { purchaseFrame } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

export const dynamic = 'force-dynamic'

const write = api('frames.buy', () => ({ purchaseFrame }))
export const POST = withWriteGuard(request => write(request))
