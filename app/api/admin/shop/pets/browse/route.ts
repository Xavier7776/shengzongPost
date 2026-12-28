import { server } from '@/lib/rust'
import { logFailure } from '@/lib/security/log'
import { readPetMetadata } from '@/lib/security/pet-assets'
// GET /api/admin/shop/pets/browse?page=1&pageSize=20&search=
// 从 codex-pets.net 浏览可用宠物
// 代理模式：避免浏览器端 CORS 问题，服务端转发并过滤掉不必要的字段
import { NextRequest, NextResponse } from 'next/server'
import { requireAdminApi } from '@/lib/auth'

export const dynamic = 'force-dynamic'
const API_BASE = 'https://codex-pets.net'

export async function GET(req: NextRequest) {
  try {
    if (!await requireAdminApi()) return NextResponse.json({ error: 'Unauthorized' }, { status: 401 })
    const url = new URL(req.url)
    const page = Math.max(1, parseInt(url.searchParams.get('page') || '1'))
    const pageSize = Math.min(50, Math.max(5, parseInt(url.searchParams.get('pageSize') || '20')))
    const search = url.searchParams.get('search') || ''

    let apiUrl = `${API_BASE}/api/pets?page=${page}&pageSize=${pageSize}`
    if (search) apiUrl += `&search=${encodeURIComponent(search)}`

    const json = await readPetMetadata(apiUrl)
    const result = server<{ pets: unknown[]; total: number; totalPages: number }>('asset.browse', json)
    return NextResponse.json({ ...result, page, pageSize })
  } catch (err) {
    logFailure('app/api/admin/shop/pets/browse', err)
    return NextResponse.json({ error: '操作失败，请稍后再试' }, { status: 500 })
  }
}
