import { useState } from 'react'
import { ArrowLeft, Check, Eye, RotateCcw, Shuffle, X } from 'lucide-react'
import StudyHeader from '@/features/study-plan/StudyHeader'
import { button, control, primary } from '@/features/study-records/RecordEditor'
import type { Question } from './model'
import { candidates, draw, type Scope } from './draw'
import Pictures from './Pictures'
import s from './bank.module.css'

type Props = {
  pool: Question[]
  initialProject: string
  initialScope: Scope
  record: (item: Question) => Promise<Question>
  leave: (review: boolean) => void
  zoom: (src: string) => void
}
type Round = { deck: Question[]; index: number; missed: Question[] }

export default function Practice({ pool, initialProject, initialScope, record, leave, zoom }: Props) {
  const [project, setProject] = useState(initialProject)
  const [scope, setScope] = useState(initialScope)
  const [limit, setLimit] = useState(0)
  const [round, setRound] = useState<Round>()
  const [revealed, setRevealed] = useState(false)
  const [saving, setSaving] = useState(false)
  const [error, setError] = useState('')
  const projects = Array.from(new Set(pool.map(t => t.project || '未分项目')))
  const available = candidates(pool, project, scope)
  const current = round?.deck[round.index]
  const count = round?.deck.length ?? 0
  const wrong = round?.missed.length ?? 0

  function start(retry?: Question[]) {
    setRound({ deck: retry ? draw(retry, 0) : draw(available, limit), index: 0, missed: [] })
    setRevealed(false)
    window.scrollTo(0, 0)
  }

  async function grade(correct: boolean) {
    if (!round || !current || !revealed || saving) return
    setError('')
    setSaving(true)
    try {
      const missed = correct ? round.missed : [...round.missed, await record(current)]
      setRevealed(false)
      setRound({ ...round, index: round.index + 1, missed })
      window.scrollTo(0, 0)
    } catch (e) {
      setError(e instanceof Error ? e.message : '错题保存失败，请重试。')
    } finally { setSaving(false) }
  }

  return <>
    <StudyHeader title="刷题模式" subtitle={round ? (project || '全部项目') + ' · ' + scope + ' · ' + count + ' 道题' : '按项目随机抽题，每轮不重复，已归档题目除外。'}>
      <button disabled={saving} onClick={() => leave(false)}><ArrowLeft />返回题库</button>
    </StudyHeader>
    <div className="mx-auto mt-6 max-w-3xl">
      {!round ? <div className={s.reader}>
        <div className="grid gap-5 py-6 font-semibold text-slate-700 sm:grid-cols-2">
          <label className="min-w-0 sm:col-span-2">练习项目
            <select className={control + ' mt-2 font-normal'} value={project} onChange={e => setProject(e.target.value)}>
              <option value="">全部项目</option>
              {projects.map(name => <option key={name}>{name}</option>)}
            </select>
          </label>
          <label>题目范围
            <select className={control + ' mt-2 font-normal'} value={scope} onChange={e => setScope(e.target.value as Scope)}>
              <option>全部</option><option>收藏</option><option>错题本</option>
            </select>
          </label>
          <label>本轮题量
            <select className={control + ' mt-2 font-normal'} value={limit} onChange={e => setLimit(Number(e.target.value))}>
              <option value={0}>全部题目</option>
              {[5, 10, 20, 50].map(n => <option key={n} value={n}>最多 {n} 道</option>)}
            </select>
          </label>
        </div>
        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-slate-200 py-5">
          <p role="status" className="text-slate-600">{available.length
            ? '本轮随机抽取 ' + Math.min(limit || available.length, available.length) + ' 道题'
            : '暂无可练习题目，请调整范围或项目。'}</p>
          <button data-primary className={primary} disabled={!available.length} onClick={() => start()}><Shuffle />开始刷题</button>
        </div>
      </div> : current ? <>
        <div className="mb-2 flex justify-between font-semibold tabular-nums text-slate-600" role="status">
          <span>第 {round.index + 1} / {count} 题</span>
          <span>答对 {round.index - wrong} · 答错 {wrong}</span>
        </div>
        <div className="mb-5 h-1.5 overflow-hidden rounded-full bg-slate-200">
          <div className="h-full bg-blue-600" style={{ width: (round.index + 1) / count * 100 + '%' }} />
        </div>
        <article className={s.reader + ' ' + s.card} key={current.id}>
          <div className={s.cover}>
            <header><span>{current.project || '未分项目'} · {current.c}</span></header>
            <h2>{current.q || '图片题'}</h2>
          </div>
          <Pictures item={current} side="q" zoom={zoom} />
          {revealed ? <div className={s.answer}>
            <h3 className="my-2 text-base font-bold text-slate-900">参考答案</h3>
            <p>{current.a}</p>
            <Pictures item={current} side="a" zoom={zoom} />
            <p className="mt-5 !text-sm text-slate-500">对照答案自评，答错会自动记入错题本。</p>
            {error && <div role="alert" className="mt-2 text-red-700">{error}</div>}
            <div className="mt-3 grid grid-cols-2 gap-3">
              <button disabled={saving} data-primary className={button + ' !text-red-700'} onClick={() => grade(false)}>
                <X />{saving ? '保存中…' : '答错了'}</button>
              <button disabled={saving} data-primary className={primary} onClick={() => grade(true)}><Check />答对了</button>
            </div>
          </div> : <button data-primary className={primary + ' mb-6 w-full'} onClick={() => setRevealed(true)}><Eye />查看答案</button>}
        </article>
      </> : <div className={s.reader + ' py-8 text-center'}>
        <h2 className="text-2xl font-bold text-slate-900">本轮完成</h2>
        <p className="mt-3 text-base text-slate-700">答对 {count - wrong} 道 · 答错 {wrong} 道 · 正确率 {Math.round((count - wrong) / count * 100)}%</p>
        {!!wrong && <p className="mt-2 text-slate-600">本轮答错的题目已记入错题本。</p>}
        <div className="mt-6 flex flex-wrap justify-center gap-2">
          {!!wrong && <button data-primary className={primary} onClick={() => start(round.missed)}><RotateCcw />重练本轮错题</button>}
          <button data-primary className={wrong ? button : primary} onClick={() => start()}><Shuffle />再来一轮</button>
          <button onClick={() => setRound(undefined)}>调整范围</button>
          {!!wrong && <button onClick={() => leave(true)}>查看错题本</button>}
        </div>
      </div>}
    </div>
  </>
}
