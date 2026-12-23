import { sql } from './_core'
import { randomUUID } from 'node:crypto'
import { plain } from '@/features/notes/organize'
import { keywords,matchNote,type Patch,type Selection } from '@/features/notes/collection-model'
import type { Draft,Entry,Quiz } from '@/features/notes/model'
import { writeMarkdown } from '@/lib/note-markdown'

export async function searchNotes(owner:number,query:string) {
  const words=keywords(query)
  const rows=await sql`SELECT id,title,folder,tags,body,quiz FROM study_live_notes
    WHERE user_id=${owner} ORDER BY updated_at DESC,id`
  return rows.flatMap(row=>{
    const body=plain(row.body).trim()
    const preview=!words.length && row.quiz.length && body.includes('今日模拟答辩题目')
      ? row.quiz.map((q:Quiz)=>q.question.split('\n')[0]).join('　') : ''
    const text=preview || (words.length || !body ? [body,...row.quiz.flatMap((q:Quiz)=>[q.question,q.answer])].join('\n') : body)
    const match=matchNote(row as Entry,text,words)
    return match?[match]:[]
  }).sort((a,b)=>b.rank-a.rank)
}

export async function importNotes(owner:number,drafts:(Draft & {tags:string[]})[]) {
  const data=JSON.stringify(drafts.map(d=>({...d,id:randomUUID()})))
  return await sql`INSERT INTO study_notes(user_id,id,title,body,folder,quiz,tags)
    SELECT ${owner},id,title,body,folder,quiz,tags FROM jsonb_to_recordset(${data}::jsonb)
      AS incoming(id uuid,title text,body jsonb,folder text,quiz jsonb,tags jsonb)
    ON CONFLICT DO NOTHING RETURNING id`
}

export async function exportNotes(owner:number,selection:Selection[]) {
  const rows=await sql`SELECT n.title,n.folder,n.tags,n.quiz,n.body FROM study_live_notes n
    JOIN jsonb_to_recordset(${JSON.stringify(selection)}::jsonb) AS s(id uuid,revision integer)
    ON n.id=s.id AND n.revision=s.revision WHERE n.user_id=${owner} ORDER BY n.updated_at DESC,n.id`
  return rows.map(row=>({title:row.title,text:writeMarkdown(row as Draft & {tags:string[]})}))
}

// Lock in UUID order and reject the entire selection if even one version or owner is stale.
export async function changeNotes(owner:number,patches:Patch[],remove:boolean) {
  const rows=await sql`WITH locked AS MATERIALIZED (
    SELECT n.id,p.folder,p.tags FROM study_live_notes n
    JOIN jsonb_to_recordset(${JSON.stringify(patches)}::jsonb) AS p(id uuid,revision integer,folder text,tags jsonb)
      ON n.id=p.id AND n.revision=p.revision WHERE n.user_id=${owner}
    ORDER BY n.id FOR UPDATE OF n
  ), ready AS (SELECT * FROM locked WHERE (SELECT count(*) FROM locked)=${patches.length}),
  removed AS (UPDATE study_notes n SET deleted_at=now() FROM ready r WHERE ${remove}::boolean AND n.user_id=${owner} AND n.id=r.id RETURNING n.id),
  changed AS (UPDATE study_notes n SET tags=coalesce(r.tags,n.tags),folder=coalesce(r.folder,n.folder),
      revision=n.revision+1,updated_at=now() FROM ready r
    WHERE NOT ${remove}::boolean AND n.user_id=${owner} AND n.id=r.id RETURNING n.id,n.revision),
  progress AS (UPDATE study_path_progress p SET revision=c.revision FROM changed c
    WHERE p.user_id=${owner} AND p.note_id=c.id AND p.revision=c.revision-1)
  SELECT id FROM removed UNION ALL SELECT id FROM changed`
  return rows.length===patches.length
}
