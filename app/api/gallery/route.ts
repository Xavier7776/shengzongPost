import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getAllGalleryImages } from '@/lib/db'

export const dynamic = 'force-dynamic'

const read = api('content.gallery', () => ({ getAllGalleryImages }))
export const GET = (request: NextRequest) => read(request)
