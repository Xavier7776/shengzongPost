import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { updateCommentStatus, deleteComment } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

type Context = { params: Promise<{ id: string }> }

const handlePATCH = api('comment.review', () => ({ updateCommentStatus }))
export const PATCH = withWriteGuard(async (request: NextRequest, ctx: Context) => handlePATCH(request, await ctx.params))

const handleDELETE = api('comment.delete', () => ({ deleteComment }))
export const DELETE = withWriteGuard(async (request: NextRequest, ctx: Context) => handleDELETE(request, await ctx.params))
