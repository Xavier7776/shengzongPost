import { beforeEach, expect, it, vi } from 'vitest'
import { getServerSession, type NextAuthOptions } from 'next-auth'
import { loadQuestionBank } from '@/lib/db/private-questions'
import ExperimentsPage from '@/app/study/questions/experiments/page'
import QuestionsPage from '@/app/study/questions/page'
import { samples } from './fixtures/questions'

vi.mock('next-auth', () => ({ getServerSession: vi.fn() }))
vi.mock('@/lib/db', () => ({ getUserByEmail: vi.fn(), getUserById: vi.fn() }))
vi.mock('@/lib/auth-rate-limit', () => ({ normalizeEmail: (value: string) => value }))
vi.mock('@/lib/db/private-questions', () => ({ loadQuestionBank: vi.fn() }))
vi.mock('@/features/questions/ExperimentResults', () => ({ default: () => null }))
vi.mock('@/features/questions/QuestionBank', () => ({ default: () => null }))

const page = (mode?: string) => QuestionsPage({ searchParams: Promise.resolve({ mode }) })
const account = { id: 7, role: 'admin', email: 'qa@example.invalid', password: 'private-hash' }
const session = vi.mocked(getServerSession as (options: NextAuthOptions) => Promise<unknown>)
const lookup = vi.mocked(loadQuestionBank)

// Exercise the real JWT callback, replacing only NextAuth's cookie transport.
function signedIn(email = account.email, id = '7') {
  return async (options: NextAuthOptions) => {
    const jwt = options.callbacks!.jwt!
    const token = await jwt({ token: { dbId: id, email, role: 'admin' } } as unknown as Parameters<typeof jwt>[0])
    expect(token).not.toHaveProperty('items')
    expect(token).not.toHaveProperty('password')
    return token.dbId ? { user: { id: token.dbId, role: token.role } } : null
  }
}
beforeEach(() => {
  vi.resetAllMocks()
  session.mockImplementation(signedIn())
  lookup.mockResolvedValue({ account, items: samples })
})

it('redirects missing or malformed sessions without reading the bank', async () => {
  session.mockResolvedValueOnce(null).mockImplementationOnce(signedIn(account.email, '0'))
  await expect(page('practice')).rejects.toThrow('NEXT_REDIRECT')
  await expect(page()).rejects.toThrow('NEXT_REDIRECT')
  expect(lookup).not.toHaveBeenCalled()
})

it('does not release data to a revoked, ordinary, or mismatched account', async () => {
  lookup.mockResolvedValueOnce(null)
    .mockResolvedValueOnce({ account: { ...account, role: 'user' }, items: samples })
    .mockResolvedValueOnce({ account: { ...account, id: 9 }, items: samples })
  for (let i = 0; i < 3; i++) await expect(page('practice')).rejects.toThrow('NEXT_REDIRECT')
  session.mockImplementationOnce(signedIn('other@example.invalid'))
  await expect(page()).rejects.toThrow('NEXT_REDIRECT')
})

it('loads a fresh bank once per request and only exposes question props', async () => {
  lookup.mockResolvedValueOnce({ account, items: [] })
  expect((await page('practice')).props).toEqual({ owner: 7, initial: [], startPractice: true })
  expect(lookup).toHaveBeenCalledExactlyOnceWith(7)
  expect((await page()).props).toEqual({ owner: 7, initial: samples, startPractice: false })
  expect(lookup).toHaveBeenCalledTimes(2)
})

it('keeps comparisons out of the ordinary bank and direct practice, including starred mistakes', async () => {
  const experiment = { ...samples[0], project: '实验结果对比', fav: true, mistakes: 2 }
  lookup.mockResolvedValue({ account, items: [experiment, ...samples.slice(1)] })
  expect((await page()).props.initial).toEqual(samples.slice(1))
  expect((await page('practice')).props.initial).toEqual(samples.slice(1))
  expect((await ExperimentsPage()).props).toEqual({
    owner: 7, initial: [experiment],
  })
  session.mockResolvedValueOnce(null)
  await expect(ExperimentsPage()).rejects.toThrow('NEXT_REDIRECT')
})
