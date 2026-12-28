import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getPostReactions, toggleReaction } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

export const dynamic = 'force-dynamic'

const read = api('reaction.get', () => ({ getPostReactions }))
export const GET = (request: NextRequest) => read(request)
const write = api('reaction.toggle', () => ({ toggleReaction, getPostReactions }))
export const POST = withWriteGuard(request => write(request))
