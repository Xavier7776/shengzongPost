import { redirect } from 'next/navigation'
import { getAdminAccountId } from '@/lib/auth'
import { listQuestions } from '@/lib/db/private-questions'
import QuestionBank from '@/features/questions/QuestionBank'

export const dynamic = 'force-dynamic'
export const metadata = { title: '私人题库 · 学习 · MindStack', robots: { index: false, follow: false } }

export default async function QuestionsPage() {
  const owner = await getAdminAccountId()
  if (!owner) redirect('/admin/login?from=questions')
  return <QuestionBank key={owner} owner={owner} initial={await listQuestions(owner)} />
}
