import { api } from '@/lib/rust-api'
import { loadStudyPlan, saveStudyPlan } from '@/lib/db/study-plans'
import { withWriteGuard } from '@/lib/security/write-guard'

const load = api('study.plan.get', () => ({ loadStudyPlan }))
const save = api('study.plan.save', () => ({ saveStudyPlan }))

export const GET = () => load()
export const PUT = withWriteGuard(request => save(request), { maxBytes: 512 * 1024 })
