import { api } from '@/lib/rust-api'
import { getSkillBySlug } from '@/lib/db-skills'
import type { NextRequest } from 'next/server'

export const dynamic = 'force-dynamic'

type Context = { params: Promise<{ slug: string }> }
const handleGET = api('skills.detail', () => ({ getSkillBySlug }))
export const GET = async (request: NextRequest, ctx: Context) => handleGET(request, await ctx.params)
