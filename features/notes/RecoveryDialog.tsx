import {useEffect,useRef,useState} from 'react'
import {Download,Upload,X,RotateCcw,Trash2} from 'lucide-react'
import type {Entry} from './model'
import {request,message} from './client'
import {downloadBackup,inspectFile,importBackup,type Preview} from './backup'
import { NoteDialog } from './NoteDialog'
import {useDecision} from './WorkspaceDialogs'
import type {TrashEntry} from './backup-model'
import s from './notes.module.css'
import c from './recovery.module.css'

export type RecoveryView='回收站'|'完整备份'
type Props={owner:number;folders:string[];initial:RecoveryView;close:()=>void;sync:(entries:Entry[])=>void}
export function Recovery({owner,folders,initial,close,sync}:Props) {
  const [view,tab]=useState(initial)
  const [list,setList]=useState<TrashEntry[]>()
  const [preview,setPreview]=useState<Preview>()
  const [working,work]=useState(false)
  const [status,say]=useState('')
  const [error,warn]=useState('')
  const modal=useRef<HTMLDialogElement>(null)
  const picker=useRef<HTMLInputElement>(null)
  const applied=useRef(false)
  const decide=useDecision()
  useEffect(()=>{
    const el=modal.current!
    el.showModal()
    const cancel=new AbortController()
    void request<TrashEntry[]>('/recovery',{owner,type:'trash'},cancel.signal)
      .then(setList).catch(e=>{if(!cancel.signal.aborted)warn(message(e))})
    return ()=>{cancel.abort();el.close()}
  },[owner])
  useEffect(()=>{
    if(!working)return
    function wait(event:BeforeUnloadEvent){
      if(applied.current)return
      event.preventDefault()
      event.returnValue=true
    }
    window.addEventListener('beforeunload',wait)
    return ()=>window.removeEventListener('beforeunload',wait)
  },[working])
  async function run(fn:()=>Promise<void>) {
    if(working)return
    work(true)
    say('')
    warn('')
    try {await fn()} catch(e){warn(message(e));say('')}
    finally {work(false)}
  }
  async function change(items:TrashEntry[],purge:boolean) {
    const title=items.length===1?'《'+(items[0].title||'未命名笔记')+'》':'全部 '+items.length+' 篇笔记'
    if(purge && !await decide({title:'彻底删除'+title+'？',detail:'原图、历史版本、专属问答和复习记录也将永久删除。此操作无法撤销。',action:'彻底删除',danger:true}))return
    await run(async()=>{
      const result=await request<{entries:Entry[];trash:TrashEntry[]}>('/recovery',{
        owner,type:purge?'purge':'restore',items:items.map(({id,revision,deleted})=>({id,revision,deleted}))
      })
      sync(result.entries)
      setList(result.trash)
      say((purge?'已彻底删除 ':'已恢复 ')+items.length+' 篇笔记')
    })
  }
  async function restore(file:Preview) {
    await run(async()=>{
      const previous=await downloadBackup(owner,folders,say,true)
      say('')
      if(!await decide({title:'替换当前笔记空间？',detail:'已发起恢复前备份下载，请先确认文件已保存。继续会用所选备份替换当前空间的全部笔记、回收站、截图和学习记录。',action:'确认替换并恢复',danger:true})) {
        say('已取消恢复，当前笔记未改变。')
        return
      }
      await importBackup(owner,file,previous,say)
      try {
        localStorage.setItem('study.emptyFolders.'+owner,JSON.stringify(file.folders))
        localStorage.setItem('study.summary.'+owner,'off')
        sessionStorage.setItem('study.restored.'+owner,'已恢复 '+file.counts.notes+' 篇笔记和 '+file.counts.images+' 张原图')
      } catch { /* Server data is already committed. */ }
      say('已恢复，正在重新打开笔记…')
      applied.current=true
      location.replace('/notes?view=library')
    })
  }
  return <NoteDialog ref={modal} className={s.modal+' '+c.dialog} aria-label="笔记恢复与备份" busy={working} dismiss={close}>
    <div className={c.top}>
      {(['回收站','完整备份'] as const).map(v=><button key={v} aria-pressed={v===view} disabled={working}
        onClick={()=>{tab(v);say('');warn('')}}>{v}</button>)}
      <button title="关闭窗口" disabled={working} onClick={close}><X/></button>
    </div>
    {view==='回收站'?<>
      <p>删除的笔记和原图会一直保留，直到你手动彻底删除。</p>
      {!list && !error && <p>正在读取…</p>}
      {list?.length===0 && <div className={c.empty}>回收站为空</div>}
      {!!list?.length && <div className={c.batch}>
        <span>{list.length} 篇笔记</span>
        <button disabled={working} onClick={()=>void change(list,false)}>全部恢复</button>
        <button className={c.red} disabled={working} onClick={()=>void change(list,true)}>清空回收站</button>
      </div>}
      <div className={c.list}>
        {list?.map(n=><div className={c.item} key={n.id}>
          <div><b>{n.title||'未命名笔记'}</b><small>{n.folder||'未分类'} · {n.images} 张原图 · {new Date(n.deleted).toLocaleString('zh-CN')} 删除</small></div>
          <button disabled={working} onClick={()=>void change([n],false)}><RotateCcw/>恢复</button>
          <button disabled={working} className={c.red} onClick={()=>void change([n],true)}><Trash2/>彻底删除</button>
        </div>)}
      </div>
    </>:<>
      <h3>导出完整备份</h3>
      <p>将笔记、原始截图、待处理截图、目录、标签、历史版本、回收站、知识关联、问答和复习记录保存到一个 JSON 文件中。文件未加密，请妥善保管。</p>
      <button className={s.primary} disabled={working} onClick={()=>void run(async()=>{
        await downloadBackup(owner,folders,say)
        say('备份校验通过，已发起下载。')
      })}><Download/>下载完整备份</button>
      <h3>从备份恢复</h3>
      <p>选取知屿备份查看内容。替换前会先下载当前空间的备份，确认后才写入。</p>
      <input type="file" hidden accept=".json,application/json" aria-label="选择完整备份文件" ref={picker} onChange={e=>{
        const file=e.target.files?.[0]
        e.target.value=''
        if(file)void run(async()=>{setPreview(undefined);say('正在校验备份…');setPreview(await inspectFile(file));say('')})
      }}/>
      <button disabled={working} className={c.outline} onClick={()=>picker.current?.click()}><Upload/>{preview?'重新选择备份':'选择备份文件'}</button>
      {preview && <div className={c.preview}>
        <b>{preview.created}</b>
        <p>{preview.counts.notes} 篇笔记 · {preview.counts.images} 张原图 · {preview.counts.versions} 个版本 · {preview.counts.threads} 段问答 · 回收站 {preview.counts.trash} 篇</p>
        <button className={s.primary} disabled={working} onClick={()=>void restore(preview)}>备份当前数据并继续</button>
      </div>}
    </>}
    {status && <div className={s.progress} role="status">{status}</div>}
    {error && <div className={s.error} role="alert">{error}</div>}
  </NoteDialog>
}
