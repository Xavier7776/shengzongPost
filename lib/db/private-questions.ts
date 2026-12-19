import { sql } from './_core'
import type { Draft, Images, Question } from '@/features/questions/model'

export async function listQuestions(owner: number): Promise<Question[]> {
  // Keep binary content out of the index and initial server render.
  return await sql`SELECT id, q, a, c, project, fav, archived, mistakes, revision,
    jsonb_array_length(images->'q') AS "qCount", jsonb_array_length(images->'a') AS "aCount"
    FROM private_questions WHERE user_id = ${owner} ORDER BY created_at DESC, id` as Question[]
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

export async function saveQuestion(owner: number, id: string, revision: number, item: Draft) {
  const { q, a, c, project, fav, archived, mistakes, images } = item
  const json = JSON.stringify(images)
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
