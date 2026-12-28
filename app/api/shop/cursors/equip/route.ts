import { api } from '@/lib/rust-api'
import { equipCursorEffect } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

export const dynamic = 'force-dynamic'

const write = api('cursors.equip', () => ({ equipCursorEffect }))
export const POST = withWriteGuard(request => write(request))
