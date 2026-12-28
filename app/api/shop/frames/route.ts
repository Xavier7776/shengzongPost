import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getAllFrames, getUserFrames, getUserEquippedFrame, getPoints } from '@/lib/db'

export const dynamic = 'force-dynamic'

const read = api('frames.list', () => ({ getAllFrames, getUserFrames, getUserEquippedFrame, getPoints }))
export const GET = (request: NextRequest) => read(request)
