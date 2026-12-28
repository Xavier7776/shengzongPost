import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getAllProjectsAdmin, getEnabledProjects, createProject } from '@/lib/db'
import { withWriteGuard } from '@/lib/security/write-guard'

export const dynamic = 'force-dynamic'

const read = api('content.projects', () => ({ getAllProjectsAdmin, getEnabledProjects }))
export const GET = (request: NextRequest) => read(request)
const write = api('content.projects.create', () => ({ createProject }))
export const POST = withWriteGuard(request => write(request))
