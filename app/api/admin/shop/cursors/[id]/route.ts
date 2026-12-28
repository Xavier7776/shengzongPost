import { api } from '@/lib/rust-api'
import { deleteCursorEffect, updateCursorEffect } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'
import type { NextRequest } from 'next/server'

export const dynamic = 'force-dynamic'

type Context = { params: Promise<{ id: string }> }
const handleDELETE = api('admin.cursors.delete', () => ({ deleteCursorEffect }))
export const DELETE = withWriteGuard(async (request: NextRequest, ctx: Context) => handleDELETE(request, await ctx.params))
const handlePATCH = api('admin.cursors.update', () => ({ updateCursorEffect }))
export const PATCH = withWriteGuard(async (request: NextRequest, ctx: Context) => handlePATCH(request, await ctx.params))
