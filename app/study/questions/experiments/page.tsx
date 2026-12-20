import { readBank } from '@/features/questions/readBank'
import ExperimentResults from '@/features/questions/ExperimentResults'

export const dynamic = 'force-dynamic'
export const metadata = { title: '实验结果对比 · MindStack', robots: { index: false, follow: false } }

export default async function ExperimentsPage() {
  const { owner, initial } = await readBank('experiments')
  return <ExperimentResults key={owner} owner={owner} initial={initial} />
}
