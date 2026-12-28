import { api } from '@/lib/rust-api'
import { purchaseCursorEffect } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

export const dynamic = 'force-dynamic'

const write = api('cursors.buy', () => ({ purchaseCursorEffect }))
export const POST = withWriteGuard(request => write(request))
