import { withWriteGuard } from '@/lib/security/write-guard'
import { upload } from '@/lib/rust-upload'

export const POST = withWriteGuard(upload('markdown'), { maxBytes: 11 * 1024 * 1024 })
