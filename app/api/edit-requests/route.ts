import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getEditRequestsByUser, createEditRequest } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

export const dynamic = 'force-dynamic'

const handleGET = api('edit.list', () => ({ getEditRequestsByUser }))
export const GET = () => handleGET()

const handlePOST = api('edit.create', () => ({ createEditRequest }))
export const POST = withWriteGuard((request: NextRequest) => handlePOST(request))
