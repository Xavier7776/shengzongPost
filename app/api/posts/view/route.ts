import { api } from '@/lib/rust-api'
import { incrementViewCount, rewardPostRead } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

export const dynamic = 'force-dynamic'

const write = api('post.view', () => ({ incrementViewCount, rewardPostRead }))
export const POST = withWriteGuard(request => write(request))
