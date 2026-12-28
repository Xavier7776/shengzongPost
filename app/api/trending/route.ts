import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getGrowthRanking, getTrending, getTrendingLanguages } from '@/lib/db-trending'

export const dynamic = 'force-dynamic'

const read = api('trending', () => ({ getGrowthRanking, getTrending, getTrendingLanguages }))
export const GET = (request: NextRequest) => read(request)
