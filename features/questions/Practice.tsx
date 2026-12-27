import type { BankBridge } from '../desk/model'
import { related } from '../desk/model'
import { useEffect, useMemo, useState } from 'react'
import { ArrowLeft, Check, Eye, RotateCcw, Shuffle, X } from 'lucide-react'
import StudyHeader from '@/features/study-plan/StudyHeader'
import { button, control, primary } from '@/features/study-records/RecordEditor'
import type { Question } from './model'
import { candidates, draw, type Scope } from './draw'
import { defenseDate, defenseDates, defenseProject, questionLabel } from './defense'
import Pictures from './Pictures'
import AnswerBody from './AnswerBody'
import QuestionText from './QuestionText'
import s from './bank.module.css'

type Props = {
  desk?: BankBridge
  initialDeck?: Question[]
  initialLimit?: number
  pool: Question[]
  initialProject: string
  initialDate?: string
  initialCategory?: string
  initialScope: Scope
  record: (item: Question) => Promise<Question>
  leave: (review: boolean) => void
  zoom: (src: string) => void
}
type Miss = { item: Question; state: 'pending' | 'saved' | 'failed'; error?: string }
type Round = { taskId?:string; deck: Question[]; index: number; missed: Miss[] }

export default function Practice({ desk, initialDeck, initialLimit=0, pool, initialProject, initialDate = '', initialCategory = '', initialScope, record, leave, zoom }: Props) {
  const [project, setProject] = useState(initialProject)
  const [date, setDate] = useState(initialDate)
  const [category, setCategory] = useState(initialCategory)
  const dates = useMemo(() => defenseDates(pool), [pool])
  const showDates = dates.length > 0 && (!project || project === defenseProject)
  const categories = useMemo(() => Array.from(new Set(pool
    .filter(t => !project || (t.project || '未分项目') === project)
    .map(t => t.c))), [pool, project])
  const [scope, setScope] = useState(initialScope)
  const [limit, setLimit] = useState(initialLimit)
  const [round, setRound] = useState<Round|undefined>(()=>desk && initialDeck?.length?
    {deck:initialLimit?initialDeck.slice(0,initialLimit):initialDeck,index:0,missed:[],taskId:desk.task?.id}:undefined)
  const [revealed, setRevealed] = useState(false)
  const projects = useMemo(() => Array.from(new Set(pool.map(t => t.project || '未分项目'))), [pool])
  const available = useMemo(() => candidates(pool, project, scope).filter(t =>
    (!date || date === defenseDate(t)) && (!category || t.c === category)
  ), [pool, project, scope, date, category])
  const task = desk?.task
  const matches = useMemo(()=>task ? related(available,task) : available,[task,available])
  const embedded=!!desk
  const nextPool=useMemo(()=>{
    if(!embedded || !initialDeck?.length)return matches
    const ids=new Set(initialDeck.map(q=>q.id))
    return pool.filter(q=>ids.has(q.id) && !q.archived)
  },[embedded,initialDeck,matches,pool])
  const drawn = round?.deck[round.index]
  const current = drawn && (pool.find(q=>q.id===drawn.id && q.revision>drawn.revision) ?? drawn)
  const count = round?.deck.length ?? 0
  const wrong = round?.missed.length ?? 0

  const pending = round?.missed.some(m => m.state === 'pending')
  const failed = round?.missed.filter(m => m.state === 'failed') ?? []
  const unsaved = pending || failed.length > 0

  useEffect(() => {
    if (!unsaved) return
    const warn = (event: BeforeUnloadEvent) => {
      event.preventDefault()
      event.returnValue = true
    }
    window.addEventListener('beforeunload', warn)
    return () => window.removeEventListener('beforeunload', warn)
  }, [unsaved])

  function start(retry?: Question[]) {
    setRound({ taskId:task?.id, deck: retry ? draw(retry, 0) : draw(nextPool, limit), index: 0, missed: [] })
    setRevealed(false)
    window.scrollTo({ top: 0, behavior: 'instant' })
  }

  // Each card occurs once per round. Responses may arrive out of order.
  function updateMiss(id: string, next: Miss) {
    setRound(prev => prev && {
      ...prev, missed: prev.missed.map(m => m.item.id === id ? next : m),
    })
  }

  async function sync(item: Question) {
    try {
      const saved = await record(item)
      updateMiss(item.id, { item: saved, state: 'saved' })
    } catch (e) {
      updateMiss(item.id, { item, state: 'failed', error: e instanceof Error ? e.message : '保存失败。' })
    }
  }

  function grade(correct: boolean) {
    if (!current || !revealed) return
    setRevealed(false)
    setRound(prev => prev && {
      ...prev, index: prev.index + 1,
      missed: correct ? prev.missed : [...prev.missed, { item: current, state: 'pending' }],
    })
    window.scrollTo({ top: 0, behavior: 'instant' })
    desk?.grade(current,correct)
    if (!correct) void sync(current)
  }

  return <>
    <StudyHeader embedded={!!desk} title="刷题模式" subtitle={desk?.summary ?? (round ? (project || '全部项目') + ' · ' + scope + ' · ' + count + ' 道题' : '按项目随机抽题，每轮不重复，已归档题目除外。')}>
      <button disabled={pending} onClick={() => {
        if (!unsaved || window.confirm('有错题尚未保存，仍要返回题库吗？')) leave(false)
      }}><ArrowLeft />{desk?'结束练习':'返回题库'}</button>
    </StudyHeader>
    <div className={desk?s.practiceBody:"mx-auto mt-6 max-w-3xl"}>
      {task && round && task.id!==round.taskId && <div className="mb-4 rounded-lg border border-blue-200 bg-blue-50 p-3">
        <p>正在保留上一轮进度。要改练「{task.title}」吗？</p>
        <button onClick={desk?.clearTask}>继续上一轮</button>
        <button disabled={unsaved} onClick={()=>{leave(false)}}>结束本轮并切换任务</button>
      </div>}
      {!round ? <div className={s.reader}>
        <div className="grid gap-5 py-6 font-semibold text-slate-700 sm:grid-cols-2">
          <label className="min-w-0 sm:col-span-2">练习项目
            <select className={control + ' mt-2 font-normal'} value={project} onChange={e => {
              setProject(e.target.value); setDate(''); setCategory('')
            }}>
              <option value="">全部项目</option>
              {projects.map(name => <option key={name}>{name}</option>)}
            </select>
          </label>
          {(showDates || category || (desk && categories.length > 0)) && <>
            <label>题目分类
              <select className={control + ' mt-2 font-normal'} value={category} onChange={e => setCategory(e.target.value)}>
                <option value="">全部分类</option>
                {categories.map(name => <option key={name}>{name}</option>)}
              </select>
            </label>
            {showDates && <label>答辩日期
              <select className={control + ' mt-2 font-normal'} value={date} onChange={e => setDate(e.target.value)}>
                <option value="">全部期次</option>
                {dates.map(day => <option key={day}>{day}</option>)}
              </select>
            </label>}
          </>}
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
          {task && <p className="w-full text-slate-600">{task.title} · 匹配 {matches.length} 题
            <button onClick={desk?.clearTask}>不限任务</button></p>}
          <p role="status" className="text-slate-600">{matches.length
            ? '本轮随机抽取 ' + Math.min(limit || matches.length, matches.length) + ' 道题'
            : '暂无可练习题目，请调整范围或项目。'}</p>
          <button data-primary className={primary} disabled={!matches.length} onClick={() => start()}><Shuffle />开始刷题</button>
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
            <header><span>{questionLabel(current)}</span></header>
            <QuestionText title text={current.q || '图片题'} />
          </div>
          <Pictures item={current} side="q" zoom={zoom} />
          {revealed ? <div className={s.answer}>
            {desk && (desk.linked(current.id)
              ? <button onClick={()=>desk.go('notes',{id:desk.linked(current.id)?.id})}>查看笔记</button>
              : <button onClick={()=>desk.link(current)}>关联笔记</button>)}
            <h3 className="my-2 text-base font-bold text-slate-900">参考答案</h3>
            <AnswerBody item={current} zoom={zoom} />
            <p className="mt-5 !text-sm text-slate-500">对照答案自评，答错会自动记入错题本。</p>
            <div className="mt-3 grid grid-cols-2 gap-3">
              <button data-primary className={button + ' !text-red-700'} onClick={() => grade(false)}>
                <X />答错了</button>
              <button data-primary className={primary} onClick={() => grade(true)}><Check />答对了</button>
            </div>
          </div> : <button data-primary className={primary + ' mb-6 w-full'} onClick={() => setRevealed(true)}><Eye />查看答案</button>}
        </article>
      </> : <div className={s.reader + ' py-8 text-center'}>
        <h2 className="text-2xl font-bold text-slate-900">本轮完成</h2>
        <p className="mt-3 text-base text-slate-700">答对 {count - wrong} 道 · 答错 {wrong} 道 · 正确率 {Math.round((count - wrong) / count * 100)}%</p>
        {!!wrong && !unsaved && <p className="mt-2 text-slate-600">本轮答错的题目已记入错题本。</p>}
        <div className="mt-6 flex flex-wrap justify-center gap-2">
          {!!wrong && <button disabled={unsaved} data-primary className={primary} onClick={() => start(round.missed.map(m => m.item))}><RotateCcw />重练本轮错题</button>}
          <button disabled={unsaved || !nextPool.length} data-primary className={wrong ? button : primary} onClick={() => start()}><Shuffle />再来一轮</button>
          {!desk && <button disabled={unsaved} onClick={() => setRound(undefined)}>调整范围</button>}
          {!!wrong && <button disabled={unsaved} onClick={() => leave(true)}>查看错题本</button>}
        </div>
      </div>}
      {pending && <p className="mt-3 text-center text-slate-500" role="status">正在同步错题…</p>}
      {failed.length > 0 && <div role="alert" className="mt-3 text-center text-red-700">
        {failed.length} 道错题未同步。{failed[0].error}
        <button onClick={() => {
          for (const { item } of failed) {
            updateMiss(item.id, { item, state: 'pending' })
            void sync(item)
          }
        }}>重试保存</button>
      </div>}
    </div>
  </>
}
