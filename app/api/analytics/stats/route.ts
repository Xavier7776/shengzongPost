import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getVisitorStats, getVisitorDailyTrend, getTopPages, getTopReferrers } from '@/lib/db'

export const dynamic = 'force-dynamic'

const read = api('admin.stats', () => ({ getVisitorStats, getVisitorDailyTrend, getTopPages, getTopReferrers }))
export const GET = (request: NextRequest) => read(request)
