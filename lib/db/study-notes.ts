import { sql } from './_core'
import type { Draft, Entry, Saved } from '@/features/notes/model'

export async function listNotes(owner: number): Promise<Entry[]> {
  return (await noteIndex(owner, false)).entries
}

// Keep the current note and directory in one snapshot. Only the first row needs a body.
export async function noteIndex(owner: number, includeLatest: boolean) {
  const rows = await sql`SELECT id, title, folder, tags, revision, updated_at AS updated,
    CASE WHEN ${includeLatest}::boolean AND n.id=(
      SELECT id FROM study_live_notes WHERE user_id=${owner} ORDER BY updated_at DESC,id LIMIT 1
    ) THEN jsonb_build_object('body',n.body,'quiz',n.quiz,'images',ARRAY(
      SELECT i.id FROM study_note_images i WHERE i.user_id=n.user_id AND i.note_id=n.id
      AND i.removed_at IS NULL ORDER BY created_at,i.id
    )) END AS latest,
    (SELECT i.id FROM study_note_images i WHERE i.user_id=n.user_id AND i.note_id=n.id
      AND i.removed_at IS NULL ORDER BY created_at,i.id LIMIT 1) AS cover FROM study_live_notes n
    WHERE user_id = ${owner} ORDER BY updated_at DESC,id`
  const entries: Entry[] = rows.map(row => ({ id: row.id, cover:row.cover??undefined, title: row.title, folder: row.folder, tags:row.tags,revision:row.revision, updated: new Date(row.updated).toISOString() }))
  const first = rows[0]
  const initial: Saved | null = first?.latest ? {
    id:first.id, revision:first.revision, title:first.title, folder:first.folder, ...first.latest,
  } : null
  return { entries, initial }
}

export async function loadNote(owner: number, id: string): Promise<Saved | null> {
  const [row] = await sql`SELECT id, revision, title, folder, body, quiz,
    ARRAY(SELECT i.id FROM study_note_images i WHERE i.user_id = n.user_id AND i.note_id = n.id AND i.removed_at IS NULL ORDER BY created_at, i.id) AS images
    FROM study_live_notes n WHERE user_id = ${owner} AND id = ${id}`
  return row ? row as Saved : null
}

export async function writeNote(owner: number, id: string, rev: number, draft: Draft) {
  const { title, folder } = draft
  const body = JSON.stringify(draft.body), quiz = JSON.stringify(draft.quiz)
  const [row] = rev === 0
    ? await sql`INSERT INTO study_notes (user_id,id,title,folder,body,quiz)
        VALUES (${owner},${id},${title},${folder},${body}::jsonb,${quiz}::jsonb)
        ON CONFLICT DO NOTHING RETURNING revision, updated_at AS updated`
    : await sql`UPDATE study_notes SET title=${title}, folder=${folder}, body=${body}::jsonb, quiz=${quiz}::jsonb,
        revision=revision+1, updated_at=now()
        WHERE user_id=${owner} AND id=${id} AND deleted_at IS NULL AND revision=${rev} RETURNING revision, updated_at AS updated`
  return row
}

export async function removeNote(owner: number, id: string, rev: number) {
  const [row] = await sql`UPDATE study_notes SET deleted_at=now() WHERE user_id=${owner} AND id=${id} AND revision=${rev} AND deleted_at IS NULL RETURNING id`
  return row
}

export async function readImage(owner: number, id: string, imageId: string): Promise<string | undefined> {
  const [row] = await sql`SELECT image FROM study_note_images i WHERE user_id=${owner} AND note_id=${id} AND id=${imageId} AND removed_at IS NULL
    AND EXISTS(SELECT 1 FROM study_live_notes n WHERE n.user_id=i.user_id AND n.id=i.note_id)`
  return row?.image
}

export async function attachImage(owner: number, id: string, imageId: string, image: string, hash: string) {
  const [row] = await sql`INSERT INTO study_note_images (user_id,note_id,id,image,fingerprint)
    SELECT user_id,id,${imageId},${image},${hash} FROM study_live_notes WHERE user_id=${owner} AND id=${id}
    ON CONFLICT DO NOTHING RETURNING id`
  return row
}

export async function removeImage(owner:number,id:string,imageId:string,revision:number) {
  const [row] = await sql`WITH prior AS (
    SELECT * FROM study_live_notes WHERE user_id=${owner} AND id=${id} AND revision=${revision} FOR UPDATE
  ), hidden AS (
    UPDATE study_note_images i SET removed_at=now() FROM prior p
    WHERE i.user_id=p.user_id AND i.note_id=p.id AND i.id=${imageId} AND removed_at IS NULL RETURNING p.id
  ), saved AS (
    INSERT INTO study_note_versions(user_id,note_id,revision,title,folder,body,quiz,tags,image_ids,created_at)
    SELECT p.user_id,p.id,p.revision,p.title,p.folder,p.body,p.quiz,p.tags,
      ARRAY(SELECT id FROM study_note_images WHERE user_id=p.user_id AND note_id=p.id AND removed_at IS NULL),p.updated_at
    FROM prior p JOIN hidden h ON h.id=p.id
  ), trimmed AS (
    DELETE FROM study_note_versions v WHERE v.user_id=${owner} AND v.note_id=${id} AND EXISTS (SELECT 1 FROM hidden)
      AND v.revision IN (SELECT revision FROM study_note_versions WHERE user_id=${owner} AND note_id=${id} ORDER BY revision DESC OFFSET 29)
  ) UPDATE study_notes n SET revision=n.revision+1,updated_at=now() FROM hidden h
    WHERE n.user_id=${owner} AND n.id=h.id RETURNING n.revision,n.updated_at AS updated`
  return row
}
