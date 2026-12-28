import { api } from '@/lib/rust-api'
import { likeGalleryImage } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'
import type { NextRequest } from 'next/server'

export const dynamic = 'force-dynamic'

type Context = { params: Promise<{ id: string }> }
const handlePOST = api('gallery.like', () => ({ likeGalleryImage }))
export const POST = withWriteGuard(async (request: NextRequest, ctx: Context) => handlePOST(request, await ctx.params))
