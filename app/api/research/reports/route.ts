import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getResearchReports, createResearchReport } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

export const dynamic = 'force-dynamic'

const read = api('research.list', () => ({ getResearchReports }))
export const GET = (request: NextRequest) => read(request)
const write = api('research.create', () => ({ createResearchReport }))
export const POST = withWriteGuard(request => write(request))
