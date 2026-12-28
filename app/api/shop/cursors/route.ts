import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getAllCursorEffects, getUserCursorEffects, getUserEquippedCursorEffect, getPoints } from '@/lib/db'

export const dynamic = 'force-dynamic'

const read = api('cursors.list', () => ({ getAllCursorEffects, getUserCursorEffects, getUserEquippedCursorEffect, getPoints }))
export const GET = (request: NextRequest) => read(request)
