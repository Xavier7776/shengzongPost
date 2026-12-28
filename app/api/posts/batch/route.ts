import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { sql } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

const publish = (slugs: string[]) => sql`UPDATE posts SET published=true, updated_at=NOW()
  WHERE slug = ANY(${slugs}) RETURNING slug`
const unpublish = (slugs: string[]) => sql`UPDATE posts SET published=false, updated_at=NOW()
  WHERE slug = ANY(${slugs}) RETURNING slug`
const remove = (slugs: string[]) => sql`DELETE FROM posts WHERE slug = ANY(${slugs}) RETURNING slug`

const handlePOST = api('article.batch', () => ({ publish, unpublish, delete: remove }))
export const POST = withWriteGuard((request: NextRequest) => handlePOST(request))
