import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getAllCommentsAdmin } from '@/lib/db'

export const dynamic = 'force-dynamic'

const read = api('comments.all', () => ({ getAllCommentsAdmin }))
export const GET = (request: NextRequest) => read(request)
