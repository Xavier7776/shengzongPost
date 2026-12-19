import { beforeEach, expect, it, vi } from 'vitest'
import { getServerSession } from 'next-auth'
import { listQuestions } from '@/lib/db/private-questions'
import QuestionsPage from '@/app/study/questions/page'

vi.mock('next-auth', () => ({ getServerSession: vi.fn() }))
vi.mock('@/lib/authOptions', () => ({ authOptions: {} }))
vi.mock('@/lib/db/private-questions', () => ({ listQuestions: vi.fn() }))
vi.mock('@/features/questions/QuestionBank', () => ({ default: () => null }))

const page = (mode?: string) => QuestionsPage({ searchParams: Promise.resolve({ mode }) })
beforeEach(() => {
  vi.clearAllMocks()
  vi.mocked(getServerSession).mockResolvedValue({ user: { id: '7', role: 'admin' } })
})

it('requires a signed admin session even for the practice shortcut', async () => {
  for (const user of [undefined, { id: '7', role: 'user' }, { id: '', role: 'admin' }]) {
    vi.mocked(getServerSession).mockResolvedValueOnce({ user })
    await expect(page('practice')).rejects.toThrow('NEXT_REDIRECT')
  }
  expect(listQuestions).not.toHaveBeenCalled()
})

it('distinguishes revoked access from an empty bank and passes the requested mode', async () => {
  vi.mocked(listQuestions).mockResolvedValueOnce(null).mockResolvedValue([])
  await expect(page('practice')).rejects.toThrow('NEXT_REDIRECT')
  expect(listQuestions).toHaveBeenCalledWith(7)
  expect((await page('practice')).props).toMatchObject({ owner: 7, initial: [], startPractice: true })
  expect((await page()).props.startPractice).toBe(false)
})
