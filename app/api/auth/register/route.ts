import { server } from '@/lib/rust'
import { logFailure } from '@/lib/security/log'
import { withWriteGuard } from '@/lib/security/write-guard'
// Register a new account with the same password policy used by reset endpoints.
import { NextRequest, NextResponse } from 'next/server'
import bcrypt from 'bcryptjs'
import crypto from 'crypto'
import { getUserByEmail, createUser, setVerifyToken } from '@/lib/db'
import { sendVerificationEmail } from '@/lib/email'
import { allowAuthAttempt, normalizeEmail, validNewPassword } from '@/lib/auth-rate-limit'

async function handlePOST(req: NextRequest) {
  let data: Record<string, unknown>
  try { data = await req.json() } catch { return NextResponse.json({ error: '无效的 JSON' }, { status: 400 }) }
  const email = normalizeEmail(data?.email)
  type Registration = { status: number; body: unknown; retry?: number }
    | { action: 'check' } | { action: 'create'; name: string; expires: number }
  const checks = {
    name: data?.name, emailValid: Boolean(email), passwordValid: validNewPassword(data?.password),
  }
  const decide = (state: object) => server<Registration>('identity.register', { ...checks, ...state })
  try {
    let step = decide({})
    if (!('status' in step) && step.action === 'check' && email) {
      const allowed = Boolean(await allowAuthAttempt(req, 'registration', email))
      step = decide({ allowed, exists: allowed && Boolean(await getUserByEmail(email)) })
    }
    if ('status' in step) return NextResponse.json(step.body, {
      status: step.status, headers: step.retry ? { 'Retry-After': String(step.retry) } : undefined,
    })
    if (step.action !== 'create' || !email || typeof data.password !== 'string') throw Error('Invalid registration state')
    const { name, expires } = step
    const hashed = await bcrypt.hash(data.password, 12)
    const user = await createUser({ email, name, password: hashed })
    const token = crypto.randomBytes(32).toString('hex')
    await setVerifyToken(user.id, token, new Date(Date.now() + expires))
    await sendVerificationEmail(email, name, token)
    return NextResponse.json({ ok: true })
  } catch (error) {
    logFailure('app/api/auth/register', error)
    return NextResponse.json({ error: '注册暂不可用，请稍后再试' }, { status: 503 })
  }
}

export const POST = withWriteGuard(handlePOST)
