import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getAllEditRequests } from '@/lib/db'

export const dynamic = 'force-dynamic'

const read = api('edits.all', () => ({ getAllEditRequests }))
export const GET = (request: NextRequest) => read(request)
