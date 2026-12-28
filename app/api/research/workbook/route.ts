import { api } from '@/lib/rust-api'
import { getResearchWorkbook, saveResearchWorkbook } from '@/lib/db/research-workbooks'
import { withWriteGuard } from '@/lib/security/write-guard'

export const dynamic = 'force-dynamic'
const load = api('workbook.get', () => ({ getResearchWorkbook }))
const save = api('workbook.save', () => ({ saveResearchWorkbook }))

export const GET = () => load()
export const PUT = withWriteGuard(request => save(request), { maxBytes: 4 * 1024 * 1024 })
