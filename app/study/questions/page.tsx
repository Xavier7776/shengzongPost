import { readBank } from '@/features/questions/readBank'
import QuestionBank from '@/features/questions/QuestionBank'

export const dynamic = 'force-dynamic'
export const metadata = { title: '我的题库 · MindStack', robots: { index: false, follow: false } }

export default async function QuestionsPage({ searchParams }: { searchParams: Promise<{ mode?: string }> }) {
  const { owner, initial } = await readBank('questions')
  const practice = (await searchParams).mode === 'practice'
  return <QuestionBank key={owner} owner={owner} initial={initial} startPractice={practice} />
}
