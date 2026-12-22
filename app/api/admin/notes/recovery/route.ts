import { noteOwner } from '@/lib/db/note-space'
import { isRecord,validId } from '@/features/questions/model'
import { digestPattern,partSize } from '@/features/notes/backup-model'
import { withWriteGuard } from '@/lib/security/write-guard'
import { allowAuthAttempt } from '@/lib/auth-rate-limit'
import { listNotes } from '@/lib/db/study-notes'
import { cleanup,readPart,recycle,replaceSnapshot,snapshot,storePart,trash } from '@/lib/db/note-recovery'
import { validateParts } from '@/lib/note-backup'

export const maxDuration=120
const reply=(body:unknown,status=200)=>Response.json(body,{status,headers:{'Cache-Control':'private, no-store'}})
const invalid=()=>reply({error:'备份不完整、格式不正确或原图校验失败。当前笔记已保留。'},400)
const stale=()=>reply({error:'数据已变动，操作未完成。请刷新后重试。'},409)
export const POST=withWriteGuard(async request=>{
  const owner=await noteOwner(request)
  const data=await request.json()
  if(!owner || !isRecord(data) || owner!==data.owner) return reply({error:'空间已切换，请刷新后重试。'},401)
  const {type,items,transfer,hash,previous,index,parts,chunk}=data
  if(type==='trash') return reply(await trash(owner))
  if(type==='restore' || type==='purge') {
    if(!Array.isArray(items) || !items.length || !items.every(i=>isRecord(i) && validId(i.id) &&
      Number.isInteger(i.revision) && typeof i.deleted==='string' && Number.isFinite(Date.parse(i.deleted))))return stale()
    if(!await recycle(owner,items,type==='purge')) return stale()
    return reply({entries:await listNotes(owner),trash:await trash(owner)})
  }
  if(type==='export') {
    if(!await allowAuthAttempt(request,'note-backup',String(owner)))return reply({error:'备份操作频繁，请稍后再试。'},429)
    return reply(await snapshot(owner))
  }
  if(!validId(transfer))return invalid()
  if(type==='release') {await cleanup(owner,transfer);return reply({ok:true})}
  if(type==='read' || type==='write') {
    if(typeof index!=='number'||!Number.isSafeInteger(index)||index<0||index>=1024)return invalid()
    if(type==='read') {
      const part=await readPart(owner,transfer,index)
      return part?reply({chunk:part}):stale()
    }
    if(typeof chunk!=='string'||!chunk.length||chunk.length>partSize)return invalid()
    if(!await allowAuthAttempt(request,'note-part',String(owner)))return reply({error:'备份分段过多，请稍后再试。'},429)
    await storePart(owner,transfer,index,chunk)
    return reply({ok:true})
  }
  if(type!=='replace'||typeof hash!=='string'||!digestPattern.test(hash)||typeof previous!=='string'||!digestPattern.test(previous)||
    typeof parts!=='number'||!Number.isSafeInteger(parts)||parts<1||parts>1024)return invalid()
  try {
    const counts=await validateParts(owner,transfer,parts,hash)
    if(!counts)return invalid()
    if(!await replaceSnapshot(owner,transfer,hash,previous))return stale()
    return reply(counts)
  } catch {return invalid()}
},{maxBytes:3*1024*1024})
