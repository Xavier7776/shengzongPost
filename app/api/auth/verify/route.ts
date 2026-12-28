import { server } from '@/lib/rust'
import { logFailure } from '@/lib/security/log'
// app/api/auth/verify/route.ts
import { NextRequest, NextResponse } from 'next/server'
import { getUserByVerifyToken, markUserVerified } from '@/lib/db'

// 邮箱验证回调路由：未调用 cookies/headers 等动态 API，需显式声明动态
// 否则 Next.js 可能缓存带 token 的重定向响应，导致后续用户验证失败
export const dynamic = 'force-dynamic'

export async function GET(req: NextRequest) {
  const token = req.nextUrl.searchParams.get('token')

  const redirect = (status: string) => NextResponse.redirect(new URL('/verify?status=' + status, req.url))
  const valid = Boolean(token && /^[a-f0-9]{64}$/.test(token))
  const decide = (state: object) => server<string>('identity.verify', { valid, ...state })
  const initial = decide({})
  if (!token || initial !== 'lookup') return redirect(initial)
  try {
    const user = await getUserByVerifyToken(token)
    const state = { found: Boolean(user), verified: Boolean(user?.verified) }
    const action = decide(state)
    if (!user || action !== 'confirm') return redirect(action)
    const committed = await markUserVerified(user.id, token)
    return redirect(decide({ ...state, committed: Boolean(committed) }))
  } catch (err) {
    logFailure('app/api/auth/verify', err)
    return redirect('error')
  }
}
