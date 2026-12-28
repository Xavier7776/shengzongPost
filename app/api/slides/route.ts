import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getAllHeroSlides, getEnabledHeroSlides, createHeroSlide } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

export const dynamic = 'force-dynamic'

const read = api('content.slides', () => ({ getAllHeroSlides, getEnabledHeroSlides }))
export const GET = (request: NextRequest) => read(request)
const write = api('content.slides.create', () => ({ createHeroSlide }))
export const POST = withWriteGuard(request => write(request))
