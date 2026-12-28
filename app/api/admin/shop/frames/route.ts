import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getAllFramesAdmin, createFrame } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

export const dynamic = 'force-dynamic'

const read = api('admin.frames', () => ({ getAllFramesAdmin }))
export const GET = (request: NextRequest) => read(request)
const write = api('admin.frames.create', () => ({ createFrame }))
export const POST = withWriteGuard(request => write(request))
