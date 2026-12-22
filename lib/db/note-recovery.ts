import { randomUUID } from 'node:crypto'
import { sql } from './_core'
import { partSize,type TrashEntry,type Snapshot } from '@/features/notes/backup-model'

export async function trash(owner:number):Promise<TrashEntry[]> {
  const rows=await sql`SELECT n.id,n.title,n.folder,n.revision,n.deleted_at AS deleted,
    (SELECT count(*)::integer FROM study_note_images i WHERE i.user_id=n.user_id AND i.note_id=n.id) AS images
    FROM study_notes n WHERE n.user_id=${owner} AND n.deleted_at IS NOT NULL ORDER BY n.deleted_at DESC`
  return rows.map(r=>({...r,deleted:new Date(r.deleted).toISOString()} as TrashEntry))
}

export async function recycle(owner:number,items:TrashEntry[],purge:boolean) {
  const rows=await sql`WITH locked AS MATERIALIZED (
    SELECT n.id FROM study_notes n JOIN jsonb_to_recordset(${JSON.stringify(items)}::jsonb) AS i(id uuid,deleted timestamptz,revision int)
      ON n.id=i.id AND n.revision=i.revision AND date_trunc('milliseconds',n.deleted_at)=i.deleted
    WHERE n.user_id=${owner} ORDER BY n.id FOR UPDATE OF n
  ), targets AS (SELECT id FROM locked WHERE (SELECT count(*) FROM locked)=${items.length}),
  wiped AS (DELETE FROM study_notes n USING targets t WHERE n.user_id=${owner} AND n.id=t.id AND ${purge}::boolean RETURNING n.id),
  recovered AS (UPDATE study_notes n SET deleted_at=NULL,updated_at=now(),revision=n.revision+1 FROM targets t
    WHERE n.id=t.id AND n.user_id=${owner} AND NOT ${purge}::boolean RETURNING n.id,n.revision),
  progress AS (UPDATE study_path_progress p SET revision=r.revision FROM recovered r
    WHERE p.user_id=${owner} AND p.note_id=r.id AND p.revision=r.revision-1),
  invalidate AS (DELETE FROM study_insights WHERE user_id=${owner} AND EXISTS (SELECT 1 FROM targets))
  SELECT id FROM wiped UNION ALL SELECT id FROM recovered`
  return rows.length===items.length
}

export async function cleanup(owner:number,transfer:string) {
  await sql`DELETE FROM study_backup_parts WHERE (user_id=${owner} AND transfer=${transfer}) OR created_at<now()-interval '1 hour'`
}

export async function snapshot(owner:number):Promise<Snapshot> {
  const transfer=randomUUID()
  await cleanup(owner,transfer)
  const [row]=await sql`INSERT INTO study_backup_parts(user_id,transfer,part,chunk)
    VALUES (${owner},${transfer},-1,study_snapshot_json(${owner}))
    RETURNING encode(sha256(convert_to(chunk,'UTF8')),'hex') AS hash,ceil(length(chunk)::numeric/${partSize})::int AS parts`
  return {transfer,hash:row.hash,parts:row.parts}
}

export async function readPart(owner:number,transfer:string,index:number) {
  const [row]=await sql`SELECT substr(chunk,${index*partSize+1},${partSize}) AS data FROM study_backup_parts
    WHERE user_id=${owner} AND transfer=${transfer} AND part=-1`
  return row?.data
}

export async function storePart(owner:number,transfer:string,index:number,data:string) {
  await sql`INSERT INTO study_backup_parts(user_id,transfer,part,chunk) VALUES (${owner},${transfer},${index},${data})
    ON CONFLICT(user_id,transfer,part) DO UPDATE SET chunk=excluded.chunk`
}
export async function replaceSnapshot(owner:number,transfer:string,hash:string,previous:string) {
  const [row]=await sql`SELECT study_replace_snapshot(${owner},${transfer},${hash},${previous}) AS ok`
  return row.ok
}
export async function stagedPart(owner:number,transfer:string,index:number) {
  const [row]=await sql`SELECT chunk FROM study_backup_parts WHERE user_id=${owner} AND transfer=${transfer} AND part=${index}`
  return row?.chunk as string|undefined
}
