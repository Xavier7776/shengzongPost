import { withWriteGuard } from '@/lib/security/write-guard'
import { upload } from '@/lib/rust-upload'

export const POST = withWriteGuard(upload('avatar'), { maxBytes: 11 * 1024 * 1024 })
