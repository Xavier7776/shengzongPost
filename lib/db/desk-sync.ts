import { sql } from './_core'
import type { Attempt, Batch, PracticeDay, SyncData } from '@/features/desk/sync-model'
import { experimentProject, type Question } from '@/features/questions/model'

export async function readStudySync(owner:number, day:string):Promise<SyncData> {
  const [row]=await sql`
    SELECT COALESCE(sum(attempts),0)::float8 AS count, COALESCE(sum(correct),0)::float8 AS correct,
      COALESCE((SELECT jsonb_object_agg(l.question_id,l.note_id)
        FROM study_question_notes l JOIN study_live_notes n ON n.user_id=l.user_id AND n.id=l.note_id
        WHERE l.user_id=${owner}),'{}'::jsonb) AS links
    FROM study_practice_events WHERE user_id=${owner} AND study_date=${day}::date`
  return {day,count:Number(row.count),correct:Number(row.correct),links:row.links}
}

export async function syncBatch(owner:number, batch:Batch) {
  // One statement so a retry can safely replay a whole batch after an interrupted response.
  await sql`WITH imported AS (
    INSERT INTO study_question_notes(user_id,question_id,note_id)
    SELECT q.user_id,q.id,n.id FROM jsonb_each_text(${JSON.stringify(batch.links)}::jsonb) l
      JOIN private_questions q ON q.user_id=${owner} AND q.id=l.key::uuid AND q.project<>${experimentProject}
      JOIN study_live_notes n ON n.user_id=q.user_id AND n.id=l.value::uuid
    ORDER BY q.id ON CONFLICT DO NOTHING
  )
  INSERT INTO study_practice_events(user_id,event_id,study_date,attempts,correct,question_id,question_title,answered_at)
  SELECT ${owner},e.id,e.day,e.count,e.correct,e.question,e.title,to_timestamp(e."answeredAt"/1000.0)
  FROM jsonb_to_recordset(${JSON.stringify(batch.grades)}::jsonb)
    AS e(id text,day date,count integer,correct integer,question uuid,title text,"answeredAt" bigint)
  ORDER BY e.id ON CONFLICT DO NOTHING`
}

export async function linkQuestion(owner:number, question:string, note:string|null, previous:string|null) {
  const [row]=await sql`
    INSERT INTO study_question_notes AS l (user_id,question_id,note_id)
    SELECT q.user_id,q.id,${note}::uuid FROM private_questions q
      WHERE q.user_id=${owner} AND q.id=${question} AND q.project<>${experimentProject}
        AND (${note}::uuid IS NULL OR EXISTS (
          SELECT 1 FROM study_live_notes n WHERE n.user_id=q.user_id AND n.id=${note}::uuid))
    ON CONFLICT (user_id,question_id) DO UPDATE SET note_id=excluded.note_id
      WHERE l.note_id IS NOT DISTINCT FROM ${previous}::uuid OR l.note_id IS NOT DISTINCT FROM excluded.note_id
        OR NOT EXISTS (SELECT 1 FROM study_live_notes n WHERE n.user_id=l.user_id AND n.id=l.note_id)
          AND l.note_id IS NOT NULL AND ${previous}::uuid IS NULL
    RETURNING question_id`
  return !!row
}

// Fetch questions added on another device through a live note or a specific attempt.
export async function linkedQuestions(owner:number, ids:string[], event?:string):Promise<Question[]> {
  const rows=await sql`SELECT q.id,q.q,q.a,q.c,q.project,q.fav,q.archived,q.mistakes,q.revision,
    to_char(q.created_at AT TIME ZONE 'Asia/Shanghai','YYYY-MM-DD') AS "createdDay",
    jsonb_array_length(q.images->'q') AS "qCount",jsonb_array_length(q.images->'a') AS "aCount"
    FROM private_questions q
    WHERE q.user_id=${owner} AND q.id=ANY(${ids}::uuid[]) AND q.project<>${experimentProject}
      AND (EXISTS (SELECT 1 FROM study_question_notes l
        JOIN study_live_notes n ON n.user_id=l.user_id AND n.id=l.note_id
        WHERE l.user_id=q.user_id AND l.question_id=q.id)
        OR EXISTS (SELECT 1 FROM study_practice_events e
          WHERE e.user_id=q.user_id AND e.event_id=${event??null} AND e.question_id=q.id))
    ORDER BY q.created_at DESC`
  return rows as Question[]
}

export async function practiceHistory(owner:number,query=''):Promise<PracticeDay[]>{
  const rows=await sql`SELECT study_date::text AS day, sum(attempts)::float8 AS count,
      sum(correct)::float8 AS correct, count(question_id)::int AS detailed
    FROM study_practice_events WHERE user_id=${owner} GROUP BY study_date
    HAVING ${query}::text='' OR strpos(study_date::text,${query})>0
      OR bool_or(strpos(lower(question_title),lower(${query}))>0)
    ORDER BY study_date DESC`
  return rows.map(row=>({day:String(row.day),count:Number(row.count),correct:Number(row.correct),detailed:Number(row.detailed)}))
}

// Resolve links only against the signed-in owner's bank. The saved excerpt belongs
// to the attempt, so later edits, deletion or offline delivery cannot rewrite it.
export async function practiceAttempts(owner:number,day:string):Promise<Attempt[]>{
  const rows=await sql`SELECT e.event_id AS id,e.question_id AS question,e.question_title AS title,
      to_char(e.answered_at AT TIME ZONE 'Asia/Shanghai','HH24:MI:SS') AS time,
      e.correct=1 AS correct,q.revision,coalesce(q.archived,false) AS archived
    FROM study_practice_events e
    LEFT JOIN private_questions q ON q.user_id=e.user_id AND q.id=e.question_id AND q.project<>${experimentProject}
    WHERE e.user_id=${owner} AND e.study_date=${day}::date AND e.question_id IS NOT NULL
    ORDER BY e.answered_at DESC,e.event_id DESC`
  return rows as Attempt[]
}
