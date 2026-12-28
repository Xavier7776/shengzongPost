import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getAllPosts, getPostsPaginated } from '@/lib/db'

export const dynamic = 'force-dynamic'

const read = api('posts.list', () => ({ getAllPosts, getPostsPaginated }))
export const GET = (request: NextRequest) => read(request)
