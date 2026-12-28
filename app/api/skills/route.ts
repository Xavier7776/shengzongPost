import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getSkills, getSkillCategories } from '@/lib/db-skills'

export const dynamic = 'force-dynamic'

const read = api('skills.list', () => ({ getSkills, getSkillCategories }))
export const GET = (request: NextRequest) => read(request)
