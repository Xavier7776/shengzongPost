import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getUserRoleById, getPostBySlugAdmin, getPostBySlug, updatePost, deletePost } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

type Context = { params: Promise<{ slug: string }> }

const handleGET = api('article.read', () => ({ getUserRoleById, getPostBySlugAdmin, getPostBySlug }))
export const GET = async (request: NextRequest, ctx: Context) => handleGET(request, await ctx.params)

const handlePATCH = api('article.patch', () => ({ updatePost }))
export const PATCH = withWriteGuard(async (request: NextRequest, ctx: Context) => handlePATCH(request, await ctx.params))

const handleDELETE = api('article.delete', () => ({ deletePost }))
export const DELETE = withWriteGuard(async (request: NextRequest, ctx: Context) => handleDELETE(request, await ctx.params))
