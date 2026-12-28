import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getUserLikedPosts } from '@/lib/db'

export const dynamic = 'force-dynamic'

const read = api('user.likes', () => ({ getUserLikedPosts }))
export const GET = (request: NextRequest) => read(request)
