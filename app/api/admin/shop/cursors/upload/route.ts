import { withWriteGuard } from '@/lib/security/write-guard'
import { upload } from '@/lib/rust-upload'

export const dynamic = 'force-dynamic'

export const POST = withWriteGuard(upload('cursor'), { maxBytes: 11 * 1024 * 1024 })
