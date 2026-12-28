import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getPoints, chargeResearch } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

export const dynamic = 'force-dynamic'

const read = api('research.points', () => ({ getPoints }))
export const GET = (request: NextRequest) => read(request)
const write = api('research.charge', () => ({ chargeResearch }))
export const POST = withWriteGuard(request => write(request))
