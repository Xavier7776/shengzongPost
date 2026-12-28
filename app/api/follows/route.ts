import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getFollowing, getFollowers, getFollowCounts, getFollowStatus, toggleFollow } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

export const dynamic = 'force-dynamic'

const read = api('follow.get', () => ({ getFollowing, getFollowers, getFollowCounts, getFollowStatus }))
export const GET = (request: NextRequest) => read(request)
const write = api('follow.toggle', () => ({ toggleFollow, getFollowCounts }))
export const POST = withWriteGuard(request => write(request))
