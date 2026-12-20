import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { NextRequest } from 'next/server'
import { POST } from '@/app/api/admin/questions/format/route'
import { getAdminAccountId } from '@/lib/auth'
import { allowAuthAttempt } from '@/lib/auth-rate-limit'

vi.mock('@/lib/auth', () => ({ getAdminAccountId: vi.fn() }))
vi.mock('@/lib/auth-rate-limit', () => ({ allowAuthAttempt: vi.fn() }))
const send = (input: object, origin = 'https://example.org') => POST(new NextRequest('https://example.org/api/admin/questions/format', {
  method: 'POST', headers: { origin }, body: JSON.stringify(input),
}))
const raw = { q: '1 + 1 = ? 答案 2', a: '' }
const response = (content: string) => Response.json({ choices: [{ message: { content } }] })

beforeEach(() => {
  vi.stubEnv('OPENCODE_GO_API_KEY', 'test')
  vi.stubGlobal('fetch', vi.fn())
  vi.mocked(getAdminAccountId).mockResolvedValue(7)
  vi.mocked(allowAuthAttempt).mockResolvedValue(true)
})
afterEach(() => { vi.unstubAllGlobals(); vi.unstubAllEnvs() })

it('only sends recognized text for an authorized formatting request', async () => {
  const expected = { q: '1 + 1 = ?', a: '2' }
  vi.mocked(fetch).mockResolvedValueOnce(response(JSON.stringify(expected)))
  const result = await send({ ...raw, images: ['private image'], project: 'private project' })
  expect(result.headers.get('cache-control')).toBe('private, no-store')
  expect(await result.json()).toEqual(expected)
  const body = JSON.parse(String(vi.mocked(fetch).mock.calls[0][1]?.body))
  expect(JSON.parse(body.messages[1].content)).toEqual(raw)
  expect(JSON.stringify(body)).not.toContain('private')
})

it('checks role, origin, length, format and usage before contacting the provider', async () => {
  vi.mocked(getAdminAccountId).mockResolvedValueOnce(null)
  expect((await send(raw)).status).toBe(401)
  expect((await send(raw, 'https://another.example')).status).toBe(403)
  for (const q of ['', 'a'.repeat(8001), 'data:image/png;base64,AA==']) {
    expect((await send({ q, a: '' })).status).toBe(400)
  }
  vi.mocked(allowAuthAttempt).mockResolvedValueOnce(false)
  expect((await send(raw)).status).toBe(429)
  vi.stubEnv('OPENCODE_GO_API_KEY', '')
  expect((await send(raw)).status).toBe(503)
  expect(fetch).not.toHaveBeenCalled()
})

it('rejects malformed AI output and keeps the source available for manual review', async () => {
  vi.mocked(fetch).mockResolvedValueOnce(response('bad json'))
  expect((await send(raw)).status).toBe(502)
})
