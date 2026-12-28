import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getAllCursorEffectsAdmin, createCursorEffect } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

export const dynamic = 'force-dynamic'

const read = api('admin.cursors', () => ({ getAllCursorEffectsAdmin }))
export const GET = (request: NextRequest) => read(request)
const write = api('admin.cursors.create', () => ({ createCursorEffect }))
export const POST = withWriteGuard(request => write(request))
