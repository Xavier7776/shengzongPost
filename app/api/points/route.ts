import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getPoints, getPointHistory } from '@/lib/db'

export const dynamic = 'force-dynamic'

const read = api('points', () => ({ getPoints, getPointHistory }))
export const GET = (request: NextRequest) => read(request)
