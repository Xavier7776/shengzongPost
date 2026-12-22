import { NoteDialog } from './NoteDialog'
import { useDecision } from './WorkspaceDialogs'
import { useRef, useState } from 'react'
import { History, X } from 'lucide-react'
import type { Entry, Saved } from './model'
import { plain, type Pending, type Version } from './organize'
import { api, request, message } from './client'
import type { useCapture } from './useCapture'
import s from './notes.module.css'

type Capture = ReturnType<typeof useCapture>
function Review({ item, entries, capture, busy }: {
  item: Pending; entries: Entry[]; capture: Capture; busy: boolean
}) {
  const { id, plan } = item
  const [target, setTarget] = useState(plan?.target ?? '')
  const source = api + '/inbox?imageId=' + id
  return <details className={s.review}>
    <summary>{!plan ? '待分析' : plan.action === 'duplicate' ? '疑似重复' : '待确认'} · {plan?.analysis.title ?? '图 ' + id.slice(0, 4).toUpperCase()}</summary>
    <a href={source} target="_blank" rel="noreferrer">
      {/* eslint-disable-next-line @next/next/no-img-element -- private authenticated screenshot */}
      <img src={source} alt="查看待确认原图" loading="lazy" />
    </a>
    {plan && <>
      <p>{plan.reason}</p><p>{plan.analysis.summary}</p>
      {plan.analysis.uncertain && <p>待核对　{plan.analysis.uncertain}</p>}
      <select aria-label="归档位置" value={target} onChange={e => setTarget(e.target.value)}>
        <option value="">新建 · {plan.analysis.folder}</option>
        {entries.map(n => <option key={n.id} value={n.id}>{n.folder || '未分类'} / {n.title || '未命名笔记'}</option>)}
      </select>
      <button className={s.primary} disabled={busy} onClick={() => void capture.apply(id, target || null, true)}>
        {target ? '确认合并' : '另存为新笔记'}
      </button>
    </>}
    {!plan && <button className={s.primary} disabled={busy} onClick={() => void capture.enqueue([{ imageId: id, mode: 'save' }])}>
      仅保存原图到当前笔记
    </button>}
    <div>
      {capture.available && <button disabled={busy} onClick={() => void capture.enqueue([{ imageId: id, mode: 'route' }])}>重新分析</button>}
      <button disabled={busy} onClick={() => void capture.discard(id)}>丢弃截图</button>
    </div>
  </details>
}

export function CapturePanel({ capture, entries, busy, jump }: {
  capture: Capture; entries: Entry[]; busy: boolean; jump: (id: string) => void
}) {
  const list = capture.pending
  const byId=new Map(entries.map(n=>[n.id,n]))
  const unfinished = list.filter(item => !item.plan).slice(0, 12)
  return <div className={s.results}>
    {capture.available && !busy && unfinished.length > 1 &&
      <button className={s.resume} onClick={() => void capture.enqueue(unfinished.map(item => ({ imageId: item.id, mode: 'route' })))}>
        继续分析 {unfinished.length} 张截图
      </button>}
    {capture.receipts.map((item, i) => <button key={i} disabled={busy || !item.id} onClick={() => jump(item.id)}>
      <span>{item.outcome}</span><strong>{item.title || '未命名笔记'}
        {byId.get(item.id)?.folder && <small>{byId.get(item.id)?.folder}</small>}
      </strong>
    </button>)}
    {!capture.waiting && list.map(item => <Review key={item.id + item.plan?.target + item.plan?.action}
      item={item} busy={busy} capture={capture} entries={entries} />)}
  </div>
}

export function Versions({ note, busy, restore,flush }: {
  note: Saved; busy: boolean; flush:()=>Promise<void>; restore: (version?: Version) => Promise<void>
}) {
  const decide=useDecision()
  const dialog = useRef<HTMLDialogElement>(null)
  const [removed, setRemoved] = useState(0)
  const [versions, setVersions] = useState<Version[]>([])
  const [status, setStatus] = useState('')
  async function read() {
    dialog.current?.showModal()
    setVersions([])
    setRemoved(0)
    setStatus('正在读取…')
    try {
      await flush()
      const {versions:snapshots,removed} = await request<{versions:Version[];removed:number}>('/inbox?history=' + note.id + '&includeRemoved=1')
      setRemoved(removed)
      setVersions(snapshots)
      setStatus(snapshots.length ? '最多保留最近 30 个版本。恢复时会先保存当前内容，并保留后来添加的截图。' : '暂无历史版本。编辑并保存笔记后，旧内容会保留在这里。')
    } catch (err) { setStatus(message(err)) }
  }
  return <>
    {note.id && <button className={s.versionButton} title="历史版本" disabled={busy} onClick={() => void read()}><History/>历史版本</button>}
    <NoteDialog className={s.modal + ' ' + s.history} ref={dialog}>
      <header>历史版本<button title="关闭" onClick={() => dialog.current?.close()}><X /></button></header>
      <p className={s.hint}>{status}</p>
      {removed>0 && <button className={s.primary} disabled={busy} onClick={()=>{
        dialog.current?.close()
        void restore()
      }}>仅找回已移除的 {removed} 张原图</button>}
      {versions.map(v => <details key={v.revision}><summary>版本 {v.revision} · {new Date(v.created).toLocaleString('zh-CN')} · {v.title}</summary>
        <small>{v.folder||'未分类'}　{v.tags?.map(t=>'#'+t).join(' ')}　{v.quiz.length} 道自测题{v.images && ' · '+v.images.length+' 张原图'}</small>
        <p>{plain(v.body)||'（空白正文）'}</p>
        {v.quiz.map((q,i)=><p key={i}>{q.question} {'\n'}{q.answer}</p>)}
        <button className={s.primary} disabled={busy} onClick={async () => {
          if (!await decide({title:'恢复此版本？',detail:'将恢复标题、目录、标签、正文、自测题和该版本的原图。当前内容会自动备份。',action:'恢复版本'})) return
          dialog.current?.close()
          await restore(v)
        }}>恢复此版本</button>
      </details>)}
    </NoteDialog>
  </>
}
