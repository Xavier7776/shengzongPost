import { withWriteGuard } from '@/lib/security/write-guard'
import { password } from '@/lib/rust-password'

export const POST = withWriteGuard(password('change', false))
export const PATCH = withWriteGuard(password('change', true))
