import type { Metadata } from 'next'
import { redirect } from 'next/navigation'
import { loadQuestionBank } from '@/lib/db/private-questions'
import { getAdminAccountId } from '@/lib/auth'
import { listStudyRecords } from '@/lib/db/study-records'
import { loadStudyPlan } from '@/lib/db/study-plans'
import { listNightlyReviews } from '@/lib/db/study-nightly'
import { chinaDate } from '@/lib/learn/document'
import { logFailure } from '@/lib/security/log'
import { defaultPlan, isPlanDate } from '@/features/study-plan/model'
import StudyWorkspace from '@/features/study-plan/StudyWorkspace'
import NightlyReviews from '@/features/study-plan/NightlyReviews'
import EmbeddedGuide from '@/features/study-plan/EmbeddedGuide'

export const dynamic = 'force-dynamic'
export const metadata: Metadata = { title: '知屿 · 学习工作台', robots: { index: false, follow: false } }

export default async function StudyPage({ searchParams }: { searchParams: Promise<{ view?: string; mode?: string }> }) {
  const userId = await getAdminAccountId()
  const query = await searchParams
  if (!userId) {
    const from = query.view === 'experiments' ? 'experiments' : query.view === 'bank' ? 'questions' : 'study'
    redirect('/admin/login?from=' + from)
  }

  const [plan, records, reviews, bank] = await Promise.allSettled([
    loadStudyPlan(userId), listStudyRecords(userId), listNightlyReviews(userId), loadQuestionBank(userId),
  ])
  if (plan.status === 'rejected') logFailure('study/plan', plan.reason)
  if (records.status === 'rejected') logFailure('study/records', records.reason)
  if (reviews.status === 'rejected') logFailure('study/nightly-reviews', reviews.reason)

  if (bank.status === 'rejected') logFailure('study/questions', bank.reason)
  const questions = bank.status === 'fulfilled' && bank.value?.account.id === userId ? bank.value.items : null
  const today = chinaDate()
  const history = records.status === 'fulfilled' ? records.value : undefined
  const earliest = history?.filter(entry => entry.date <= today && isPlanDate(entry.date)).at(-1)?.date
  const fallback = { snapshot: defaultPlan(earliest ?? today), revision: 0 }

  return <StudyWorkspace key={userId} owner={userId} bank={questions}
    start={query.mode === 'practice' ? 'practice' : query.view}
    initialPlan={plan.status === 'fulfilled' ? plan.value ?? fallback : fallback} initialRecords={history}
    loadFailed={plan.status === 'rejected'} today={today} aiAvailable={Boolean(process.env.OPENCODE_GO_API_KEY?.trim())}
    embeddedGuide={<EmbeddedGuide />}
    nightlyReview={<NightlyReviews reviews={reviews.status === 'fulfilled' ? reviews.value : null} />} />
}
