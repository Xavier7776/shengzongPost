import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getAllUsers } from '@/lib/db'

export const dynamic = 'force-dynamic'

const read = api('admin.users', () => ({ getAllUsers }))
export const GET = (request: NextRequest) => read(request)
