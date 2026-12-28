import { NextRequest } from 'next/server'
import { beforeEach, expect, it, vi } from 'vitest'
import { getServerSession, type NextAuthOptions } from 'next-auth'
import { POST } from '@/app/api/admin/desk-read/route'
import { loadDeskHome, loadDeskNote } from '@/lib/db/desk-home'
import { loadQuestionBank } from '@/lib/db/private-questions'
import { manifest } from '@/lib/rust'
import { mergeRows, revisions } from '@/features/desk/delta'

vi.mock('next-auth', () => ({ getServerSession: vi.fn() }))
vi.mock('@/lib/db', () => ({ getUserByEmail: vi.fn(), getUserById: vi.fn() }))
vi.mock('@/lib/auth-rate-limit', () => ({ normalizeEmail: (value: string) => value }))
vi.mock('@/lib/db/private-questions', () => ({ loadQuestionBank: vi.fn() }))
vi.mock('@/lib/db/desk-home', () => ({ loadDeskHome: vi.fn(), loadDeskNote: vi.fn() }))

const account = { id: 7, role: 'admin', email: 'test@example.invalid', password: 'private-hash' }
const session = vi.mocked(getServerSession as (options: NextAuthOptions) => Promise<unknown>)
const data = { plan: null, records: { order: [], changes: [] } }
const read = (params = {}) => POST(new NextRequest('https://example.org/api/admin/desk-read', {
  method: 'POST', body: JSON.stringify({ owner: 7, view: 'home', ...params }),
}))

beforeEach(() => {
  vi.resetAllMocks()
  vi.mocked(loadDeskHome).mockResolvedValue({ account, data })
  session.mockImplementation(async options => {
    const jwt = options.callbacks!.jwt!
    const token = await jwt({ token: { dbId: '7', email: account.email } } as unknown as Parameters<typeof jwt>[0])
    return token.dbId ? { user: { id: token.dbId, role: token.role } } : null
  })
})

it('keeps credentials and the question bank out of the task response', async () => {
  const response = await read({ known: { a: 2 }, revision: 5 })
  expect(response.headers.get('cache-control')).toBe('private, no-store')
  expect(await response.json()).toEqual({ owner: 7, data })
  expect(loadDeskHome).toHaveBeenCalledExactlyOnceWith(7, { a: 2 }, 5)
  expect(loadQuestionBank).not.toHaveBeenCalled()
})

it('rejects stale identities, expired sessions, revoked roles and mismatched accounts', async () => {
  session.mockResolvedValueOnce(null)
  expect((await read()).status).toBe(401)
  expect((await read({ owner: 8 })).status).toBe(401)
  expect(loadDeskHome).not.toHaveBeenCalled()
  for (const change of [{ role: 'user' }, { email: 'other@example.invalid' }, { id: 8 }]) {
    vi.mocked(loadDeskHome).mockResolvedValueOnce({ account: { ...account, ...change }, data })
    expect((await read()).status).toBe(401)
  }
})

it('reads the bank separately using an account-scoped manifest', async () => {
  vi.mocked(loadQuestionBank).mockResolvedValue({ account, items: [], order: ['q'] })
  expect(await (await read({ view: 'bank', known: { q: 3 } })).json()).toEqual({
    owner: 7, data: { order: ['q'], changes: [] },
  })
  expect(loadQuestionBank).toHaveBeenCalledExactlyOnceWith(7, { q: 3 })
  expect(loadDeskHome).not.toHaveBeenCalled()
})

it('checks the signed owner and revision even for cached note bodies', async () => {
  const note = '10000000-0000-4000-8000-000000000001'
  vi.mocked(loadDeskNote).mockResolvedValue({ account, data: { revision: 4, note: null } })
  expect((await read({ view: 'note', note: 'bad' })).status).toBe(400)
  expect(await (await read({ view: 'note', note, revision: 4 })).json()).toEqual({
    owner: 7, data: { revision: 4, note: null },
  })
  expect(loadDeskNote).toHaveBeenCalledExactlyOnceWith(7, note, 4)
})

it('applies changed rows, removes deleted rows and rejects incomplete snapshots', () => {
  const base = ['a', 'b', 'c'].map(id => ({ id, revision: 1 }))
  const changed = { id: 'c', revision: 2 }
  const next = mergeRows(base, { order: ['c', 'b'], changes: [changed] })
  expect(next).toEqual([changed, base[1]])
  expect(next[1]).toBe(base[1])
  expect(manifest(revisions(next))).toEqual({ b: 1, c: 2 })
  expect(manifest({ b: -1 })).toEqual({})
  expect(() => mergeRows(base, { order: ['missing'], changes: [] })).toThrow()
})
