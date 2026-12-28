import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { createPost, getAdminUserId } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

async function create(record: Parameters<typeof createPost>[0]) {
  return createPost({ ...record, author_id: record.author_id ?? await getAdminUserId() })
}

const handlePOST = api('article.create', () => ({ create }))
export const POST = withWriteGuard((request: NextRequest) => handlePOST(request))
