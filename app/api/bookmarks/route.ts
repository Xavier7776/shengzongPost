import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { isBookmarked, getUserBookmarks, toggleBookmark } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

export const dynamic = 'force-dynamic'

const read = api('bookmark.get', () => ({ isBookmarked, getUserBookmarks }))
export const GET = (request: NextRequest) => read(request)
const write = api('bookmark.toggle', () => ({ toggleBookmark }))
export const POST = withWriteGuard(request => write(request))
