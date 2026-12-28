import { withWriteGuard } from '@/lib/security/write-guard'
import { upload } from '@/lib/rust-upload'
import { api } from '@/lib/rust-api'
import { getPostImages, deletePostImage } from '@/lib/db'
import type { NextRequest } from 'next/server'

const list = api('images.list', () => ({ getPostImages }))
const remove = api('images.delete', () => ({
  deletePostImage: async (id: number) => (await deletePostImage(id))?.public_id ?? null,
}))
export const GET = (request: NextRequest) => list(request)
export const DELETE = withWriteGuard(request => remove(request), { maxBytes: 11 * 1024 * 1024 })

export const POST = withWriteGuard(upload('post'), { maxBytes: 11 * 1024 * 1024 })
