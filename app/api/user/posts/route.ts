import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getPostsByAuthor } from '@/lib/db'

export const dynamic = 'force-dynamic'

const read = api('user.posts', () => ({ getPostsByAuthor }))
export const GET = (request: NextRequest) => read(request)
