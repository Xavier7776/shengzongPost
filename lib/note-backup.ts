import { createHash } from 'node:crypto'
import { isRecord,validId } from '@/features/questions/model'
import { isDraft,parseAnalysis } from '@/features/notes/model'
import { validTags } from '@/features/notes/collection-model'
import { fingerprint } from './ai/note-image'
import { stagedPart } from './db/note-recovery'

const tables=['study_notes','study_note_versions','study_note_images','study_note_inbox','study_note_links',
  'study_note_reviews','study_review_log','study_review_settings','study_note_threads','study_note_messages',
  'study_path_progress','study_insights'] as const
const reference=(item:unknown)=>isRecord(item) && validId(item.id) && typeof item.title==='string' && typeof item.quote==='string'
export async function validateSnapshot(raw:string,hash:string) {
  if(createHash('sha256').update(raw).digest('hex')!==hash)return null
  const data:unknown=JSON.parse(raw)
  if(!isRecord(data) || tables.some(key=>!Array.isArray(data[key]) ||
    !data[key].every(r=>isRecord(r) && !('user_id' in r)))) return null
  const rows=data as Record<typeof tables[number],Record<string,unknown>[]>
  for(const r of [...rows.study_notes,...rows.study_note_versions]) {
    if(!(r.tags===null && 'note_id' in r || validTags(r.tags)) ||
       typeof r.revision!=='number' || !Number.isSafeInteger(r.revision) || r.revision<1 || !isDraft(r)) return null
  }
  for(const r of [...rows.study_note_images,...rows.study_note_inbox]) {
    const hash=await fingerprint(r.image)
    if(!hash || (r.fingerprint!==null && r.fingerprint!==hash))return null
    if(r.plan!=null && (!isRecord(r.plan) || !parseAnalysis(JSON.stringify(r.plan.analysis)) ||
      typeof r.plan.reason!=='string' || !(r.plan.target===null || validId(r.plan.target))))return null
  }
  for(const r of rows.study_note_messages) {
    if(!Array.isArray(r.sources) || !r.sources.every(reference))return null
  }
  for(const r of rows.study_insights) {
    const c=r.content
    if(!isRecord(c) || !Array.isArray(c.points) || !Array.isArray(c.path) ||
      !c.points.every(p=>reference(p) && typeof p.point==='string') ||
      !c.path.every(s=>isRecord(s) && validId(s.id) && typeof s.title==='string' && typeof s.task==='string' && typeof s.reason==='string'))return null
  }
  const trash=rows.study_notes.filter(n=>n.deleted_at!=null).length
  return {notes:rows.study_notes.length-trash,trash,images:rows.study_note_images.length+rows.study_note_inbox.length,
    versions:rows.study_note_versions.length,threads:rows.study_note_threads.length}
}

export async function validateParts(owner:number,transfer:string,parts:number,hash:string) {
  const chunks:string[]=[]
  for(let index=0;index<parts;index++) {
    const chunk=await stagedPart(owner,transfer,index)
    if(!chunk)return null
    chunks.push(chunk)
  }
  return validateSnapshot(chunks.join(''),hash)
}
