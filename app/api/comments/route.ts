import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getApprovedComments, createComment, toggleCommentLike } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

const handleGET = api('comment.list', () => ({ getApprovedComments }))
export const GET = (request: NextRequest) => handleGET(request)

const handlePOST = api('comment.create', () => ({ createComment }))
export const POST = withWriteGuard((request: NextRequest) => handlePOST(request))

const handlePATCH = api('comment.like', () => ({ toggleCommentLike }))
export const PATCH = withWriteGuard((request: NextRequest) => handlePATCH(request))
