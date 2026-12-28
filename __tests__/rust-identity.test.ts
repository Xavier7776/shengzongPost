// @vitest-environment node
import { beforeEach, it, expect, vi } from 'vitest'
import { NextRequest } from 'next/server'
import { GET as verify } from '@/app/api/auth/verify/route'
import { POST as register } from '@/app/api/auth/register/route'
import { POST as send, PATCH as change } from '@/app/api/user/password/route'

const io = vi.hoisted(() => ({
  getUserById: vi.fn(), getUserByEmail: vi.fn(), createUser: vi.fn(), setVerifyToken: vi.fn(),
  markUserVerified: vi.fn(), getUserByVerifyToken: vi.fn(), getUserByVerifyTokenAndId: vi.fn(),
  updateUserPassword: vi.fn(), quota: vi.fn(), send: vi.fn(), session: vi.fn(), sendVerificationEmail: vi.fn(),
}))
vi.mock('@/lib/db', () => io)
vi.mock('@/lib/db/_core', () => ({ sql: vi.fn() }))
vi.mock('@/lib/email', () => io)
vi.mock('@/lib/authOptions', () => ({ authOptions: {} }))
vi.mock('next-auth', () => ({ getServerSession: io.session }))
vi.mock('resend', () => ({ Resend: class { emails = { send: io.send } } }))
vi.mock('@/lib/auth-rate-limit', async original => ({
  ...await original<typeof import('@/lib/auth-rate-limit')>(), allowAuthAttempt: io.quota,
}))
const address = 'fixture@example.invalid'
const req = (data: object, method = 'POST') => new NextRequest('https://example.test/api/test', {
  method, headers: { 'content-type': 'application/json' }, body: JSON.stringify(data),
})
const valid = { email: address, name: '  User  ', password: 'local-fixture-credential' }
beforeEach(() => {
  vi.resetAllMocks()
  io.quota.mockResolvedValue(true)
  io.session.mockResolvedValue({ user: { id: '7' } })
  io.send.mockResolvedValue({})
})
it('checks registration policy and rate limits before creating an account or sending mail', async () => {
  expect((await register(req({ ...valid, password: '短'.repeat(25) }))).status).toBe(400)
  expect(io.quota).not.toHaveBeenCalled()
  io.quota.mockResolvedValueOnce(false)
  expect((await register(req(valid))).headers.get('retry-after')).toBe('3600')
  expect(io.getUserByEmail).not.toHaveBeenCalled()
  io.getUserByEmail.mockResolvedValueOnce({ id: 8 })
  expect((await register(req(valid))).status).toBe(409)
  expect(io.createUser).not.toHaveBeenCalled()
  io.createUser.mockResolvedValue({ id: 7 })
  expect((await register(req(valid))).status).toBe(200)
  expect(io.createUser).toHaveBeenCalledWith({ email: address, name: 'User', password: expect.stringMatching(/^\$2/) })
  expect(io.sendVerificationEmail).toHaveBeenCalledWith(address, 'User', io.setVerifyToken.mock.calls[0][1])
})
it('reports verification success only after consuming the token', async () => {
  const redirect = async (token: string) => (await verify(new NextRequest('https://example.test/api/auth/verify?token=' + token))).headers.get('location')
  expect(await redirect('invalid')).toContain('status=invalid')
  expect(io.getUserByVerifyToken).not.toHaveBeenCalled()
  const token = 'b'.repeat(64)
  io.getUserByVerifyToken.mockResolvedValue({ id: 7, verified: false })
  io.markUserVerified.mockResolvedValueOnce(false).mockResolvedValueOnce(true)
  expect(await redirect(token)).toContain('status=expired')
  expect(await redirect(token)).toContain('status=success')
  io.getUserByVerifyToken.mockResolvedValueOnce({ id: 7, verified: true })
  expect(await redirect(token)).toContain('status=already')
  expect(io.markUserVerified).toHaveBeenCalledTimes(2)
})
it('binds password changes to the signed-in account and refuses stale updates', async () => {
  io.getUserById.mockResolvedValueOnce({ id: 7, email: address, password: null })
  expect((await send(req({}))).status).toBe(400)
  expect(io.send).not.toHaveBeenCalled()
  io.getUserById.mockResolvedValue({ id: 7, email: address, password: 'previous' })
  expect((await send(req({ user_id: 9 }))).status).toBe(200)
  expect(io.send).toHaveBeenCalledOnce()
  const code = io.setVerifyToken.mock.calls[0][1]
  const request = () => req({ code, user_id: 9, newPassword: valid.password }, 'PATCH')
  io.getUserByVerifyTokenAndId.mockResolvedValue({ id: 7, password: 'previous' })
  io.updateUserPassword.mockResolvedValueOnce(false).mockResolvedValueOnce(true)
  expect((await change(request())).status).toBe(400)
  expect((await change(request())).status).toBe(200)
  expect(io.getUserByVerifyTokenAndId).toHaveBeenCalledWith(code, 7)
  expect(io.updateUserPassword).toHaveBeenCalledWith(7, expect.stringMatching(/^\$2/), code, 'previous')
})
