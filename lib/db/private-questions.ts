import { sql } from './_core'
import { experimentProject, type Draft, type Images, type Question } from '@/features/questions/model'
import type { User } from './users'

type BankAccount = Pick<User, 'id' | 'email' | 'password' | 'role'>

export async function loadQuestionBank(owner: number, known?: Record<string, number>): Promise<{
  account: BankAccount; order?: string[]; items: Question[]
} | null> {
  // One account row, including an empty list for a newly-created admin.
  // Keep credentials separate from the explicit projection sent to the client.
  const [row] = await sql`SELECT u.id, u.email, u.password, u.role,
    CASE WHEN ${!!known} THEN ARRAY(SELECT id FROM private_questions WHERE user_id = u.id
      AND project <> ${experimentProject} ORDER BY created_at DESC, id) END AS ids,
    COALESCE((SELECT json_agg(qs) FROM (
      SELECT t.id, t.q, t.a, t.c, t.project, t.fav, t.archived, t.mistakes, t.revision,
        to_char(t.created_at AT TIME ZONE 'Asia/Shanghai', 'YYYY-MM-DD') AS "createdDay",
        jsonb_array_length(t.images->'q') AS "qCount", jsonb_array_length(t.images->'a') AS "aCount"
      FROM private_questions t WHERE t.user_id = u.id
        AND (${!known} OR t.project <> ${experimentProject})
        AND (${JSON.stringify(known ?? {})}::jsonb ->> t.id::text) IS DISTINCT FROM t.revision::text
      ORDER BY t.created_at DESC, t.id
    ) qs), '[]'::json) AS items
    FROM users u WHERE u.id = ${owner} AND u.role = 'admin'`
  if (!row) return null
  const { items, ids, ...account } = row
  return { account: account as BankAccount, order: ids as string[], items: items as Question[] }
}

export async function questionImages(owner: number, id: string, revision: number): Promise<Images | null> {
  const [row] = await sql`SELECT images FROM private_questions
    WHERE user_id = ${owner} AND id = ${id} AND revision = ${revision}`
  return row?.images ?? null
}

// A single image request should not transfer every other attachment from Postgres.
export async function questionImage(owner: number, id: string, revision: number, side: 'q' | 'a', index: number): Promise<string | null> {
  const [row] = await sql`SELECT images -> ${side}::text ->> ${index}::int AS image
    FROM private_questions WHERE user_id = ${owner} AND id = ${id} AND revision = ${revision}`
  return row?.image ?? null
}

export async function saveQuestion(owner: number, id: string, revision: number, item: Draft, noteId?: string) {
  const { q, a, c, project, fav, archived, mistakes, images } = item
  const json = JSON.stringify(images)
  if (revision === 0 && noteId) {
    const [created] = await sql`WITH added AS (
      INSERT INTO private_questions (user_id, id, q, a, c, project, fav, archived, mistakes, images)
      SELECT n.user_id, ${id}, ${q}, ${a}, ${c}, ${project}, ${fav}, ${archived}, ${mistakes}, ${json}::jsonb
      FROM study_live_notes n WHERE n.user_id=${owner} AND n.id=${noteId}
      ON CONFLICT DO NOTHING RETURNING user_id, id, revision
    ), linked AS (
      INSERT INTO study_question_notes(user_id,question_id,note_id)
      SELECT user_id,id,${noteId} FROM added
    ) SELECT revision FROM added`
    return created?.revision
  }
  const rows = revision === 0
    ? await sql`INSERT INTO private_questions (user_id, id, q, a, c, project, fav, archived, mistakes, images)
      VALUES (${owner}, ${id}, ${q}, ${a}, ${c}, ${project}, ${fav}, ${archived}, ${mistakes}, ${json}::jsonb)
      ON CONFLICT DO NOTHING RETURNING revision`
    : await sql`UPDATE private_questions SET q = ${q}, a = ${a}, c = ${c}, project = ${project},
      fav = ${fav}, archived = ${archived}, images = ${json}::jsonb, revision = revision + 1
      WHERE user_id = ${owner} AND id = ${id} AND revision = ${revision} RETURNING revision`
  return rows[0]?.revision
}

export async function markQuestion(owner: number, id: string, revision: number, fav: boolean, archived: boolean) {
  const [row] = await sql`UPDATE private_questions SET fav = ${fav}, archived = ${archived}, revision = revision + 1
    WHERE user_id = ${owner} AND id = ${id} AND revision = ${revision} RETURNING revision`
  return row?.revision
}

export async function updateMistakes(owner: number, id: string, revision: number, clear: boolean) {
  const [row] = await sql`UPDATE private_questions
    SET mistakes = CASE WHEN ${clear}::boolean THEN 0 ELSE LEAST(mistakes::bigint + 1, 2147483647) END,
      revision = revision + 1
    WHERE user_id = ${owner} AND id = ${id} AND revision = ${revision} AND NOT archived
    RETURNING revision`
  return row?.revision
}

export async function deleteQuestion(owner: number, id: string, revision: number) {
  const [row] = await sql`DELETE FROM private_questions
    WHERE user_id = ${owner} AND id = ${id} AND revision = ${revision} RETURNING revision`
  return row?.revision
}
