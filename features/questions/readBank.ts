import { redirect } from 'next/navigation'
import { getServerSession } from 'next-auth'
import { createAuthOptions } from '@/lib/authOptions'
import { loadQuestionBank } from '@/lib/db/private-questions'
import { experimentProject } from './model'

export async function readBank(section: 'questions' | 'experiments') {
  const login = '/admin/login?from=' + section
  // Request-local only. Never put questions in a JWT, session, or shared cache.
  let pending: ReturnType<typeof loadQuestionBank> | undefined
  const session = await getServerSession(createAuthOptions(async id => {
    pending = loadQuestionBank(id)
    const account = (await pending)?.account
    return account?.id === id ? account : null
  }))
  const user = session?.user as { id?: string; role?: string } | undefined
  const owner = Number(user?.id)
  if (user?.role !== 'admin' || !Number.isSafeInteger(owner) || owner <= 0) redirect(login)

  const bank = await pending
  if (!bank || bank.account.id !== owner) redirect(login)
  return { owner, initial: bank.items.filter(t => (t.project === experimentProject) === (section === 'experiments')) }
}
