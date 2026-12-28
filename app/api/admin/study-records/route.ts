import { api } from '@/lib/rust-api'
import { deleteStudyRecord, insertStudyRecords, listStudyRecords, updateStudyRecord } from '@/lib/db/study-records'
import { withWriteGuard } from '@/lib/security/write-guard'

export const dynamic = 'force-dynamic'
const load = api('study.records.get', () => ({ listStudyRecords }))
const save = api('study.records.write', () => ({ deleteStudyRecord, insertStudyRecords, updateStudyRecord }))

export const GET = () => load()
export const POST = withWriteGuard(request => save(request), { maxBytes: 4 * 1024 * 1024 })
