import { server } from '@/lib/rust'
import { safeLink, safePostImageUrl } from '@/shared/markdown/sanitize'
import { logFailure } from '@/lib/security/log'
import { withWriteGuard } from '@/lib/security/write-guard'
// app/api/user/profile/route.ts
import { NextRequest, NextResponse } from 'next/server'
import { getServerSession } from 'next-auth'
import { authOptions } from '@/lib/authOptions'
import { sql, getUserById, getUserEquippedFrame, getUserEquippedCursorEffect, getPoints } from '@/lib/db'

export const dynamic = 'force-dynamic'

// GET /api/user/profile        → 当前登录用户
// GET /api/user/profile?id=xxx → 指定用户公开信息
export async function GET(req: NextRequest) {
  const idParam = req.nextUrl.searchParams.get('id')

  try {
    if (idParam) {
      // 公开资料，不需要登录
      const user = await getUserById(Number(idParam))
      if (!user) return NextResponse.json({ error: '用户不存在' }, { status: 404 })
      const equippedFrame = await getUserEquippedFrame(user.id)
      return NextResponse.json({
        id: user.id, name: user.name, avatar: safePostImageUrl(user.avatar), bio: user.bio,
        title: user.title, motto: user.motto, location: user.location,
        website: safeLink(user.website), github_url: safeLink(user.github_url), twitter_url: safeLink(user.twitter_url),
        tech_stack: user.tech_stack, created_at: user.created_at,
        equipped_frame_css_key: equippedFrame?.css_key ?? null,
      })
    }

    // 自己的完整资料
    const session = await getServerSession(authOptions)
    if (!session?.user) return NextResponse.json({ error: '未登录' }, { status: 401 })
    const userId = Number((session.user as { id?: string }).id)
    if (!userId) return NextResponse.json({ error: '用户信息异常' }, { status: 400 })

    const rows = await sql`SELECT id, email, name, phone, bio, avatar,
      location, website, github_url, twitter_url, motto, tech_stack, title, equipped_frame
      FROM users WHERE id=${userId} LIMIT 1`
    if (!rows[0]) return NextResponse.json({ error: '用户不存在' }, { status: 404 })
    const [equippedFrame, equippedCursor, points] = await Promise.all([
      getUserEquippedFrame(userId),
      getUserEquippedCursorEffect(userId),
      getPoints(userId),
    ])
    const row = rows[0] as Record<string, unknown>
    return NextResponse.json({
      ...row,
      avatar: safePostImageUrl(row.avatar as string | null), website: safeLink(row.website as string | null), github_url: safeLink(row.github_url as string | null), twitter_url: safeLink(row.twitter_url as string | null),
      points,
      equipped_frame_css_key: equippedFrame?.css_key ?? null,
      equipped_cursor_effect: equippedCursor ?? null,   // 跟随效果仅自己可见
    }, { headers: { 'Cache-Control': 'no-store' } })
  } catch (err) {
    logFailure('app/api/user/profile', err)
    return NextResponse.json({ error: '读取失败' }, { status: 500 })
  }
}

// PATCH /api/user/profile
async function handlePATCH(req: NextRequest) {
  const session = await getServerSession(authOptions)
  if (!session?.user) return NextResponse.json({ error: '未登录' }, { status: 401 })
  const userId = Number((session.user as { id?: string }).id)
  if (!userId) return NextResponse.json({ error: '用户信息异常' }, { status: 400 })

  try {
    const body = await req.json()
    const unsafeLink = [body?.website, body?.github_url, body?.twitter_url].some(
      value => typeof value === 'string' && value.trim() && !safeLink(value),
    )
    const result = server<{ error: string } | {
      name: string; tech_stack: string[]; phone: string | null; bio: string | null; avatar: string | null
      location: string | null; website: string | null; github_url: string | null; twitter_url: string | null
      motto: string | null; title: string | null
    }>('site.profile', {
      body, unsafeLink,
      unsafeAvatar: typeof body?.avatar === 'string' && Boolean(body.avatar) && !safePostImageUrl(body.avatar),
    })
    if ('error' in result) return NextResponse.json(result, { status: 400 })
    const { name, phone, bio, avatar, location, website, github_url, twitter_url, motto, tech_stack, title } = result
    await sql`UPDATE users SET
      name=${name}, phone=${phone}, bio=${bio}, avatar=${avatar},
      location=${location}, website=${website},
      github_url=${github_url}, twitter_url=${twitter_url},
      motto=${motto}, tech_stack=${tech_stack},
      title=${title}
      WHERE id=${userId}`
    return NextResponse.json({ ok: true })
  } catch (err) {
    logFailure('app/api/user/profile', err)
    return NextResponse.json({ error: '保存失败，请重试' }, { status: 500 })
  }
}

export const PATCH = withWriteGuard(handlePATCH)
