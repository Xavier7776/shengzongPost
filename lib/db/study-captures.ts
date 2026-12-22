import { sql } from './_core'
import type { Candidate, Pending, Plan, Version } from '@/features/notes/organize'
import type { Draft } from '@/features/notes/model'

export async function inbox(owner: number) {
  return await sql`SELECT id, plan FROM study_note_inbox WHERE user_id=${owner} ORDER BY created_at` as Pending[]
}

export async function pendingImage(owner: number, id: string) {
  const [row] = await sql`SELECT image,plan FROM study_note_inbox WHERE user_id=${owner} AND id=${id}`
  return row as { image: string; plan: Plan | null } | undefined
}

export async function dropPending(owner: number, id: string) {
  await sql`DELETE FROM study_note_inbox WHERE user_id=${owner} AND id=${id}`
}

export async function savePlan(owner: number, id: string, plan: Plan) {
  const [row] = await sql`UPDATE study_note_inbox SET plan=${JSON.stringify(plan)}::jsonb
    WHERE user_id=${owner} AND id=${id} RETURNING id`
  return !!row
}

export async function duplicateImage(owner: number, fingerprint: string, data: string) {
  const [row] = await sql`SELECT i.note_id AS id, n.title,n.deleted_at AS trashed,i.removed_at AS hidden FROM study_note_images i
    JOIN study_notes n ON n.user_id=i.user_id AND n.id=i.note_id
    WHERE i.user_id=${owner} AND (i.fingerprint=${fingerprint} OR (i.fingerprint IS NULL AND i.image=${data}))
    LIMIT 1`
  return row
}

export async function stageImage(owner: number, id: string, image: string, fingerprint: string) {
  const [row] = await sql`INSERT INTO study_note_inbox (user_id,id,image,fingerprint)
    VALUES (${owner},${id},${image},${fingerprint})
    ON CONFLICT (user_id,fingerprint) DO UPDATE SET fingerprint=EXCLUDED.fingerprint
    RETURNING id, plan`
  return row as Pending
}

// Use short, bounded excerpts. Neither account IDs nor database keys go to the model.
export async function candidates(owner: number, active: string | null, last: string | null, pinned = false): Promise<Candidate[]> {
  return await sql`WITH picked AS (
    SELECT id,title,folder,revision,body, row_number() OVER
      (ORDER BY (id=${last}::uuid) DESC, (id=${active}::uuid) DESC, updated_at DESC) AS rank
    FROM study_live_notes WHERE user_id=${owner} AND (NOT ${pinned}::boolean OR id=${active}::uuid)
  )
  SELECT id,title,folder,revision, CASE WHEN rank <= 12 THEN
    right(COALESCE((SELECT string_agg(t #>> '{}', E'\\n') FROM jsonb_path_query(body,'$.**.text') AS t), ''),
      CASE WHEN rank <= 2 THEN 1800 ELSE 420 END) ELSE '' END AS excerpt
  FROM picked WHERE rank<=80 ORDER BY rank` as Candidate[]
}

export async function history(owner: number, id: string): Promise<Version[]> {
  return await sql`SELECT title,folder,body,quiz,tags,image_ids AS images,revision,created_at AS created FROM study_note_versions v
    WHERE user_id=${owner} AND note_id=${id} AND EXISTS(SELECT 1 FROM study_live_notes n WHERE n.user_id=v.user_id AND n.id=v.note_id)
    ORDER BY revision DESC LIMIT 30` as Version[]
}

// Consume a staged screenshot only if the revision we read still exists. Archive, document,
// attachment and queue removal share one transaction, including failures on unique pixels.
export async function fileCapture(owner: number, imageId: string, id: string, rev: number, draft: Draft) {
  const body = JSON.stringify(draft.body), quiz = JSON.stringify(draft.quiz)
  const { title, folder } = draft
  const [row] = await sql`WITH source AS (
      SELECT * FROM study_note_inbox WHERE user_id=${owner} AND id=${imageId} FOR UPDATE
    ), prior AS (
      SELECT * FROM study_live_notes WHERE user_id=${owner} AND id=${id} AND revision=${rev} FOR UPDATE
    ), added AS (
      INSERT INTO study_notes (user_id,id,title,folder,body,quiz)
      SELECT user_id,${id}::uuid,${title},${folder},${body}::jsonb,${quiz}::jsonb
      FROM source WHERE ${rev}::int=0 ON CONFLICT DO NOTHING RETURNING user_id,id,revision,updated_at
    ), changed AS (
      UPDATE study_notes n SET title=${title},folder=${folder},body=${body}::jsonb,quiz=${quiz}::jsonb,
        revision=n.revision+1,updated_at=now()
      FROM prior p,source s WHERE n.user_id=p.user_id AND p.user_id=s.user_id AND n.id=p.id AND n.revision=p.revision
      RETURNING n.user_id,n.id,n.revision,n.updated_at
    ), target AS (
      SELECT * FROM added UNION ALL SELECT * FROM changed
    ), attached AS (
      INSERT INTO study_note_images (user_id,note_id,id,image,fingerprint)
      SELECT s.user_id,t.id,s.id,s.image,s.fingerprint FROM source s JOIN target t ON s.user_id=t.user_id
      RETURNING user_id,id
    ), consumed AS (
      DELETE FROM study_note_inbox i USING attached a WHERE i.user_id=a.user_id AND i.id=a.id
    )
    SELECT revision,updated_at AS updated FROM target`
  return row
}

export async function removedCount(owner:number,id:string) {
  const [row]=await sql`SELECT count(*)::int AS total FROM study_note_images i JOIN study_live_notes n
    ON n.user_id=i.user_id AND n.id=i.note_id
    WHERE i.user_id=${owner} AND i.note_id=${id} AND i.removed_at IS NOT NULL`
  return row.total as number
}

export async function restoreImages(owner:number,id:string,revision:number) {
  const [row]=await sql`WITH changed AS (
    UPDATE study_notes n SET revision=n.revision+1,updated_at=now()
      WHERE n.user_id=${owner} AND n.id=${id} AND n.revision=${revision} AND n.deleted_at IS NULL
      AND EXISTS (SELECT 1 FROM study_note_images i WHERE i.user_id=n.user_id AND i.note_id=n.id AND i.removed_at IS NOT NULL)
      RETURNING n.user_id,n.id,n.revision,n.updated_at,n.tags
    ), recovered AS (
      UPDATE study_note_images i SET removed_at=NULL FROM changed c
        WHERE i.user_id=c.user_id AND i.note_id=c.id AND i.removed_at IS NOT NULL
    ) SELECT revision,updated_at AS updated,tags FROM changed`
  return row
}

export async function restoreVersion(owner: number, id: string, rev: number, version: number) {
  const [row] = await sql`WITH prior AS (
    SELECT * FROM study_live_notes WHERE user_id=${owner} AND id=${id} AND revision=${rev} FOR UPDATE
  ), changed AS (
    UPDATE study_notes n SET title=v.title,folder=v.folder,body=v.body,quiz=v.quiz,tags=coalesce(v.tags,n.tags),revision=n.revision+1,updated_at=now()
    FROM prior p, study_note_versions v WHERE v.user_id=p.user_id AND v.note_id=p.id AND v.revision=${version}
      AND n.id=p.id AND n.user_id=p.user_id AND n.revision=p.revision
    RETURNING n.id,n.revision,n.updated_at,n.tags,v.image_ids
  ), recovered AS (
    UPDATE study_note_images i SET removed_at=NULL FROM changed c
    WHERE i.user_id=${owner} AND i.note_id=c.id AND i.id=ANY(c.image_ids) AND i.removed_at IS NOT NULL
  )
  SELECT revision,tags,updated_at AS updated FROM changed`
  return row
}
