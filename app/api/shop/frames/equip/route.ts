import { api } from '@/lib/rust-api'
import { equipFrame } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

export const dynamic = 'force-dynamic'

const write = api('frames.equip', () => ({ equipFrame }))
export const POST = withWriteGuard(request => write(request))
