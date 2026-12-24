import { useMemo,useRef,useState } from 'react'
import { request,message,type useNotebook } from './client'
import type { Entry } from './model'
import { tagsOf,validTags,type Hit,type MarkdownFile,type Patch } from './collection-model'
import { useDecision } from './WorkspaceDialogs'

type Book=ReturnType<typeof useNotebook>
type Result=Entry[]
const refOf=({id,revision}:Entry)=>({id,revision})
async function download(files:MarkdownFile[]) {
  const safe=(title:string)=>Array.from(title,c=>c.charCodeAt(0)<32?'_':c).join('').replace(/[<>:"/\\|?*]/g,'_').trim().slice(0,100)||'未命名笔记'
  let blob:Blob
  let name:string
  if(files.length===1) {
    name=safe(files[0].title)+'.md'
    blob=new Blob([files[0].text],{type:'text/markdown;charset=utf-8'})
  } else {
    const {zipSync,strToU8}=await import('fflate')
    const entries=Object.fromEntries(files.map((f,i)=>[String(i+1).padStart(3,'0')+'-'+safe(f.title)+'.md',strToU8(f.text)]))
    blob=new Blob([new Uint8Array(zipSync(entries))],{type:'application/zip'})
    name='知屿笔记.zip'
  }
  const link=document.createElement('a')
  link.href=URL.createObjectURL(blob)
  link.download=name
  link.click()
  setTimeout(()=>URL.revokeObjectURL(link.href),30000)
}

export function useLibrary(owner:number,book:Book,folders:string[],startLibrary:boolean,sync:(entries:Entry[],affected:Patch[])=>void) {
  const decide=useDecision()
  const [active,show]=useState(startLibrary)
  const [tag,filterTag]=useState('')
  const [query,search]=useState('')
  const [selected,select]=useState<string[]>([])
  const [working,work]=useState(false)
  const [feedback,say]=useState(()=>{
    try{return sessionStorage.getItem('study.restored.'+owner)??''}catch{return ''}
  })
  const searchBox=useRef<HTMLInputElement>(null)
  const tags=useMemo(()=>tagsOf(book.items.flatMap(item=>item.tags??[])).sort((a,b)=>a.localeCompare(b,'zh-CN')),[book.items])
  const [results,setResults]=useState<{query:string;entries:Entry[];hits:Hit[]}>()
  const [previews,setPreviews]=useState<{entries:Entry[];text:Map<string,string>}>()
  function clear() {select([]);search('');setResults(undefined);filterTag('');say('')}
  async function run(operation:()=>Promise<string>) {
    if(working || book.processing.current) return false
    work(true)
    say('')
    try { await book.flush(); say(await operation());return true }
    catch(err) {say(message(err));return false}
    finally {work(false)}
  }
  async function submit(type:'delete'|'edit',rows:Patch[],success:string) {
    if(!rows.length) {say('所选笔记无需更改。');return}
    return run(async()=>{
      const current=book.current.current
      const data=rows.map(row=>row.id===current.id?{...row,revision:current.revision}:row)
      const result=await request<Result>('/library',{type,owner,rows:data})
      sync(result,data)
      select([])
      if(tag && !result.some(n=>n.tags?.includes(tag))) filterTag('')
      return success
    })
  }
  async function remove(list:Entry[]) {
    const label=list.length===1?'《'+(list[0].title||'未命名笔记')+'》':list.length+' 篇笔记'
    if(await decide({title:'将'+label+'移入回收站？',detail:'原图、历史版本和学习记录都会保留，可随时恢复。',action:'移入回收站'}))
      await submit('delete',list.map(refOf),list.length+' 篇笔记已移入回收站')
  }
  async function move(list:Entry[]) {
    const folder=await decide({title:'新建目录并移动',action:'创建并移动',folders,current:list[0].folder})
    if(folder!==null) await submit('edit',list.filter(n=>n.folder!==folder).map(n=>({...refOf(n),folder})),'已移至'+(folder||'未分类'))
  }
  async function labels(list:Entry[],mode:'add'|'remove'|'rename',existing='') {
    const remove=mode==='remove'
    let name=existing
    if(!remove || !existing) {
      const action=mode==='rename'?'重命名':remove?'移除标签':'添加标签'
      const result=await decide({title:action,action,input:'标签名称',initial:existing,
        detail:mode==='rename'?'会更新所有使用该标签的笔记。':list.length+' 篇笔记',
        suggestions:mode==='rename'?undefined:remove?tagsOf(list.flatMap(n=>n.tags??[])):tags})
      if(result===null) return
      name=tagsOf([result])[0]||''
      if(!validTags([name])) {say('标签名称最多 32 字，不含逗号。');return}
      name=tags.find(t=>t.toLowerCase()===name.toLowerCase() && t!==existing)??name
    }
    if(remove && existing && active && !await decide({title:'删除标签「'+existing+'」？',detail:'将从 '+list.length+' 篇笔记移除此标签，笔记会保留。',action:'删除标签',danger:true})) return
    const rows=list.flatMap(n=>{
      const before=n.tags??[]
      const after=remove?before.filter(t=>t.toLowerCase()!==name.toLowerCase()):tagsOf([...before.filter(t=>t.toLowerCase()!==existing.toLowerCase()),name])
      return JSON.stringify(before)===JSON.stringify(after)?[]:[{...refOf(n),tags:after}]
    })
    if(rows.some(r=>!validTags(r.tags))) {say('每篇笔记最多 32 个标签。');return}
    await submit('edit',rows,'已更新 '+rows.length+' 篇笔记的标签')
  }
  function exportFiles(list:Entry[]) {
    return run(async()=>{
      const current=book.current.current
      const rows=list.map(n=>n.id===current.id?{id:current.id,revision:current.revision}:refOf(n))
      const files=await request<MarkdownFile[]>('/library',{owner,type:'export',rows})
      await download(files)
      return '已导出 '+files.length+' 篇笔记'
    })
  }
  async function importFiles(input:File[],reset:()=>void) {
    if(!input.length) return
    if(input.length>50 || input.reduce((sum,f)=>sum+f.size,0)>3*1024*1024 || input.some(f=>!f.size || !/\.(md|markdown)$/i.test(f.name))) {
      say('请选择 1 至 50 个非空 Markdown 文件，合计不超过 3 MB。')
      return
    }
    if(!await decide({title:'导入 '+input.length+' 篇笔记？',detail:'将按文件中的目录和标签新建笔记。同名笔记会保留，图片链接仅保留文字。',action:'确认导入'})) return
    await run(async()=>{
      const decode=new TextDecoder('utf-8',{fatal:true})
      const files=await Promise.all(input.map(async f=>{
        if(f.size>1200000) throw new Error(f.name+' 超出了单篇限制。')
        try {return {name:f.name,text:decode.decode(await f.arrayBuffer())}}
        catch {throw new Error(f.name+' 需要使用 UTF-8 编码。')}
      }))
      const result=await request<Result>('/library',{owner,type:'import',files})
      sync(result,[])
      clear()
      reset()
      return '成功导入 '+files.length+' 篇笔记'
    })
  }
  return {results,setResults,previews,setPreviews,active,show,tag,filterTag,query,search,selected,select,working,feedback,say,searchBox,tags,clear,
    remove,move,labels,exportFiles,importFiles,
    removeFolder:async(folder:string,list:Entry[])=>{
      if(!await decide({title:'移除目录「'+folder+'」？',detail:list.length+' 篇笔记将移至未分类，正文和标签都会保留。',action:'移除目录'}))return
      return submit('edit',list.map(n=>({...refOf(n),folder:''})),'目录已移除，笔记已保留')
    }}
}
