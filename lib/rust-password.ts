import { randomInt } from 'node:crypto'
import bcrypt from 'bcryptjs'
import { Resend } from 'resend'
import type { NextRequest } from 'next/server'
import { getUserById, getUserByEmail, setVerifyToken, getUserByVerifyTokenAndId, getUserByVerifyTokenAndEmail, updateUserPassword } from './db'
import { allowAuthAttempt, normalizeEmail, validNewPassword } from './auth-rate-limit'
import { logFailure } from './security/log'
import { server } from './rust'

type Decision =
  | { status: number; body: unknown; retry?: number }
  | { action: 'quota'; scope: 'forgot-send' | 'forgot-verify' | 'password-send' | 'password-verify' }
  | { action: 'send'; expires: number }
  | { action: 'read' | 'update' | 'masked' }
function decide(state: object) {
  return server<Decision>('identity.password', state)
}
function reply(decision: Decision) {
  if (!('status' in decision)) throw Error('Unexpected password state')
  return Response.json(decision.body, {
    status: decision.status, headers: decision.retry ? { 'Retry-After': String(decision.retry) } : undefined,
  })
}

function sendCode(reset: boolean, email: string, code: string) {
  return new Resend(process.env.RESEND_API_KEY).emails.send({
    from: process.env.EMAIL_FROM ?? 'MindStack <noreply@zshengzong.top>', to: email,
    subject: reset ? '【MindStack】重置密码验证码' : '【MindStack】修改密码验证码',
    html: reset ? '<p>请使用下方验证码重置密码（10 分钟有效）：</p><p style="font-size:28px;font-weight:bold;letter-spacing:0.15em">' +
          code + '</p><p>如果不是你本人操作，请忽略本邮件。</p>' : `
      <div style="font-family:-apple-system,sans-serif;max-width:480px;margin:0 auto;padding:40px 24px;color:#111;">
        <div style="margin-bottom:28px;">
          <span style="font-size:11px;font-weight:800;letter-spacing:.2em;text-transform:uppercase;color:#2563eb;">MindStack</span>
          <h1 style="margin:8px 0 0;font-size:22px;font-weight:900;letter-spacing:-.03em;">修改密码验证码</h1>
        </div>
        <p style="color:#666;font-size:14px;line-height:1.6;margin-bottom:28px;">
          你正在修改账号密码，请使用以下验证码完成操作。验证码有效期 <strong>10 分钟</strong>，请勿泄露给他人。
        </p>
        <div style="background:#f4f7ff;border-radius:16px;padding:28px;text-align:center;margin-bottom:28px;">
          <span style="font-size:40px;font-weight:900;letter-spacing:.25em;color:#2563eb;">${code}</span>
        </div>
        <p style="color:#aaa;font-size:12px;">如果这不是你的操作，请忽略此邮件。你的密码不会发生任何变化。</p>
      </div>
    `,
  })
}

// Only booleans and the signed-in account ID enter the decision module.
// Account-bound token lookup and the atomic update stay in the SQL adapter.
async function run(request: NextRequest, mode: 'change' | 'reset', verify: boolean) {
  const reset = mode === 'reset'
  const actor = reset ? null : (await (await import('./rust-session')).currentIdentity()).actor
  const initial = decide({ stage: 'session', mode, actor })
  if ('status' in initial) return reply(initial)
  const body = reset || verify ? await request.json() : null
  const email = reset ? normalizeEmail(body?.email) : null
  const code = body?.code, password = body?.newPassword
  const checks = {
    actor, mode, verify, emailValid: Boolean(email),
    codeValid: typeof code === 'string' && /^\d{6}$/.test(code),
    passwordValid: verify && validNewPassword(password),
  }
  const quota = decide(checks)
  if ('status' in quota || quota.action !== 'quota') return reply(quota)
  const allowed = await allowAuthAttempt(request, quota.scope, email ?? String(actor))
  const state = { ...checks, allowed: Boolean(allowed) }
  if (!allowed) return reply(decide(state))
  if (verify) {
    const user = reset ? await getUserByVerifyTokenAndEmail(code, email!)
      : await getUserByVerifyTokenAndId(code, actor!)
    const lookup = { ...state, found: Boolean(user) }
    const decision = decide(lookup)
    if (!user || 'status' in decision || decision.action !== 'update') return reply(decision)
    const hash = await bcrypt.hash(password, 12)
    const committed = await updateUserPassword(reset ? user.id : actor!, hash, code, user.password)
    return reply(decide({ ...lookup, committed: Boolean(committed) }))
  }
  const user = reset ? await getUserByEmail(email!) : await getUserById(actor!)
  const lookup = { ...state, found: Boolean(user), local: Boolean(user?.password) }
  let decision = decide(lookup)
  if (user && !('status' in decision) && decision.action === 'send') {
    const value = randomInt(100000, reset ? 1000000 : 999999).toString()
    await setVerifyToken(reset ? user.id : actor!, value, new Date(Date.now() + decision.expires))
    const { error } = await sendCode(reset, user.email, value)
    if (error) logFailure('password/' + mode, error)
    decision = decide({ ...lookup, sent: !error })
  }
  if ('status' in decision || decision.action !== 'masked') return reply(decision)
  const address = reset ? email! : user!.email
  return Response.json({ ok: true, email: address.replace(/(.{2}).+(@.+)/, '$1***$2') })
}

export function password(mode: 'change' | 'reset', verify: boolean) {
  return async (request: NextRequest) => {
    if (mode === 'change') return run(request, mode, verify)
    try { return await run(request, mode, verify) } catch (error) {
      logFailure('app/api/user/forgot-password', error)
      return Response.json({ error: '暂不可用，请稍后再试' }, { status: 503 })
    }
  }
}
