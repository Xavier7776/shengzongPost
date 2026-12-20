import { redirect } from 'next/navigation'
import { getServerSession } from 'next-auth'
import { createAuthOptions } from '@/lib/authOptions'
import { loadQuestionBank } from '@/lib/db/private-questions'
import QuestionBank from '@/features/questions/QuestionBank'

export const dynamic = 'force-dynamic'
export const metadata = { title: '我的题库 · MindStack', robots: { index: false, follow: false } }

async function readBank() {
  // Request-local only. Never put questions in a JWT, session, or shared cache.
  let pending: ReturnType<typeof loadQuestionBank> | undefined
  const session = await getServerSession(createAuthOptions(async id => {
    pending = loadQuestionBank(id)
    const account = (await pending)?.account
    return account?.id === id ? account : null
  }))
  const user = session?.user as { id?: string; role?: string } | undefined
  const owner = Number(user?.id)
  if (user?.role !== 'admin' || !Number.isSafeInteger(owner) || owner <= 0) redirect('/admin/login?from=questions')

  const bank = await pending
  if (!bank || bank.account.id !== owner) redirect('/admin/login?from=questions')
  return { owner, initial: bank.items }
}

export default async function QuestionsPage({ searchParams }: { searchParams: Promise<{ mode?: string }> }) {
  const { owner, initial } = await readBank()
  const practice = (await searchParams).mode === 'practice'
  return <QuestionBank key={owner} owner={owner} initial={initial} startPractice={practice} />
}
