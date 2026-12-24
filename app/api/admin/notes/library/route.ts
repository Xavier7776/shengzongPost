import { noteOwner } from '@/lib/db/note-space'
import { listNotes } from '@/lib/db/study-notes'
import { importNotes,exportNotes,changeNotes,searchNotes,previewNotes } from '@/lib/db/note-library'
import { withWriteGuard } from '@/lib/security/write-guard'
import { readMarkdown } from '@/lib/note-markdown'
import { previewBatchSize,validTags,type Patch } from '@/features/notes/collection-model'
import { isRecord,validId } from '@/features/questions/model'
import { textOK } from '@/features/notes/model'
import { allowAuthAttempt } from '@/lib/auth-rate-limit'

const reply=(data:unknown,status=200)=>Response.json(data,{status,headers:{'Cache-Control':'private, no-store'}})
const invalid=()=>reply({error:'请检查所选笔记、目录或标签。'},400)
const stale=()=>reply({error:'笔记已更改或已被删除，请刷新后重新选择。'},409)
function validRow(row:unknown):row is Patch {
  return isRecord(row) && validId(row.id) && Number.isSafeInteger(row.revision) &&
    Number(row.revision)>0 && Number(row.revision)<2147483647 &&
    (row.folder===undefined || textOK(row.folder,60)) && (row.tags===undefined || validTags(row.tags))
}
export const POST=withWriteGuard(async request=>{
  const owner=await noteOwner(request)
  const input:unknown=await request.json()
  if(!owner || !isRecord(input) || input.owner!==owner) return reply({error:'空间已切换，请刷新页面。'},401)
  const {type,query,files,rows}=input
  if(type==='search' && textOK(query,160)) return reply(await searchNotes(owner,query))
  if(type==='import') {
    if(!Array.isArray(files) || !files.length || files.length>50) return invalid()
    if(!await allowAuthAttempt(request,'note-upload',String(owner))) return reply({error:'导入过于频繁，请稍后重试。'},429)
    const drafts=[]
    for(const file of files) {
      if(!isRecord(file) || !textOK(file.name,255) || !/\.(md|markdown)$/i.test(file.name) || !textOK(file.text,300000)) return invalid()
      try {drafts.push(readMarkdown({name:file.name,text:file.text}))}
      catch {return reply({error:file.name+' 无法导入，请检查 UTF-8 编码、文件内容和长度。未保存本批文件。'},400)}
    }
    await importNotes(owner,drafts)
  } else {
    if(!Array.isArray(rows) || !rows.length || rows.length>1000 || !rows.every(validRow) ||
      new Set(rows.map(r=>r.id.toLowerCase())).size!==rows.length) return invalid()
    if(type==='previews') {
      if(rows.length>previewBatchSize) return invalid()
      return reply(await previewNotes(owner,rows))
    }
    if(type==='export') {
      const result=await exportNotes(owner,rows)
      return result.length===rows.length?reply(result):stale()
    }
    if(type!=='delete' && (type!=='edit' || rows.some(r=>r.tags===undefined && r.folder===undefined))) return invalid()
    if(!await changeNotes(owner,rows,type==='delete')) return stale()
  }
  return reply(await listNotes(owner))
},{maxBytes:4*1024*1024})
