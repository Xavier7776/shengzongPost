import { redirect } from 'next/navigation'
import { getServerSession } from 'next-auth'
import { authOptions } from '@/lib/authOptions'
import { listQuestions } from '@/lib/db/private-questions'
import QuestionBank from '@/features/questions/QuestionBank'

export const dynamic = 'force-dynamic'
export const metadata = { title: '私人题库 · 学习 · MindStack', robots: { index: false, follow: false } }

export default async function QuestionsPage({ searchParams }: { searchParams: Promise<{ mode?: string }> }) {
  const session = await getServerSession(authOptions)
  const user = session?.user as { id?: string; role?: string } | undefined
  const owner = Number(user?.id)
  if (user?.role !== 'admin' || !Number.isSafeInteger(owner) || owner <= 0) redirect('/admin/login?from=questions')

  // listQuestions checks the current database role and ownership together.
  const initial = await listQuestions(owner)
  if (!initial) redirect('/admin/login?from=questions')
  const practice = (await searchParams).mode === 'practice'
  return <QuestionBank key={owner} owner={owner} initial={initial} startPractice={practice} />
}
