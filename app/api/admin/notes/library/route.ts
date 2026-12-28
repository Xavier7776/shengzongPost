import { noteOwner } from '@/lib/db/note-space'
import { listNotes } from '@/lib/db/study-notes'
import { importNotes,exportNotes,changeNotes,searchNotes,previewNotes } from '@/lib/db/note-library'
import { withWriteGuard } from '@/lib/security/write-guard'
import { readMarkdown } from '@/lib/note-markdown'
import { validTags, type Patch, type ImportFile } from '@/features/notes/collection-model'
import { server } from '@/lib/rust'
import { allowAuthAttempt } from '@/lib/auth-rate-limit'

const reply=(data:unknown,status=200)=>Response.json(data,{status,headers:{'Cache-Control':'private, no-store'}})
const invalid=()=>reply({error:'请检查所选笔记、目录或标签。'},400)
const stale=()=>reply({error:'笔记已更改或已被删除，请刷新后重新选择。'},409)
export const POST=withWriteGuard(async request=>{
  const owner=await noteOwner(request)
  const body=await request.json()
  const {type}=server<{type:'denied'|'invalid'|'search'|'import'|'previews'|'export'|'delete'|'edit'}>(
    'private.request',{owner,target:'library',body})
  if(type==='denied'||!owner)return reply({error:'空间已切换，请刷新页面。'},401)
  if(type==='invalid')return invalid()
  const {query,files,rows}:{query:string;files:ImportFile[];rows:Patch[]}=body
  if(type==='search')return reply(await searchNotes(owner,query))
  if(type==='import') {
    if(!await allowAuthAttempt(request,'note-upload',String(owner))) return reply({error:'导入过于频繁，请稍后重试。'},429)
    const drafts=[]
    for(const file of files) {
      try {drafts.push(readMarkdown({name:file.name,text:file.text}))}
      catch {return reply({error:file.name+' 无法导入，请检查 UTF-8 编码、文件内容和长度。未保存本批文件。'},400)}
    }
    await importNotes(owner,drafts)
  } else {
    // Keep the same Unicode NFC normalization as the tag editor.
    if(rows.some(row=>row.tags!==undefined&&!validTags(row.tags)))return invalid()
    if(type==='previews') {
      return reply(await previewNotes(owner,rows))
    }
    if(type==='export') {
      const result=await exportNotes(owner,rows)
      return result.length===rows.length?reply(result):stale()
    }
    if(!await changeNotes(owner,rows,type==='delete')) return stale()
  }
  return reply(await listNotes(owner))
},{maxBytes:4*1024*1024})
