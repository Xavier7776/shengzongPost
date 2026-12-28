import { api } from '@/lib/rust-api'
import { createStudyPairing, revokeStudyDevice, studyDevice } from '@/lib/db/study-sync'
import { withWriteGuard } from '@/lib/security/write-guard'

export const dynamic = 'force-dynamic'
const read = api('study.device.get', () => ({ studyDevice }))
const write = api('study.device.write', () => ({ createStudyPairing, revokeStudyDevice }))
export const GET = () => read()
export const POST = withWriteGuard(request => write(request), { maxBytes: 1024 })
