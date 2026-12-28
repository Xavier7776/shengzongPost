import { api } from '@/lib/rust-api'
import { getResearchReportById, deleteResearchReport } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'
import type { NextRequest } from 'next/server'

export const dynamic = 'force-dynamic'

type Context = { params: Promise<{ id: string }> }
const handleGET = api('research.detail', () => ({ getResearchReportById }))
export const GET = async (request: NextRequest, ctx: Context) => handleGET(request, await ctx.params)
const handleDELETE = api('research.delete', () => ({ deleteResearchReport }))
export const DELETE = withWriteGuard(async (request: NextRequest, ctx: Context) => handleDELETE(request, await ctx.params))
