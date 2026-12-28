import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getEditRequestById, reviewEditRequest } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

type Context = { params: Promise<{ id: string }> }

const handleGET = api('edit.admin', () => ({ getEditRequestById }))
export const GET = async (request: NextRequest, ctx: Context) => handleGET(request, await ctx.params)

const handlePATCH = api('edit.review', () => ({ reviewEditRequest }))
export const PATCH = withWriteGuard(async (request: NextRequest, ctx: Context) => handlePATCH(request, await ctx.params))
