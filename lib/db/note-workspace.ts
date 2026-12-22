import { randomUUID } from 'node:crypto'
import { sql } from './_core'
import type { Answer } from '@/features/notes/learning'
import { defaults, dayStart, type Settings, type Conversation, type Edge, type Scope, type Thread, type Turn } from '@/features/notes/workspace'

export async function edges(owner:number) {
  return await sql`SELECT first_id AS a, second_id AS b FROM study_note_links l WHERE user_id=${owner}
    AND EXISTS(SELECT 1 FROM study_live_notes n WHERE n.user_id=l.user_id AND n.id=l.first_id)
    AND EXISTS(SELECT 1 FROM study_live_notes n WHERE n.user_id=l.user_id AND n.id=l.second_id)` as Edge[]
}

export async function threads(owner:number, search:string, offset:number) {
  return await sql`SELECT id,title,scope,anchor,turns,updated_at AS updated FROM study_live_threads t
    WHERE t.user_id=${owner} AND (${search}='' OR EXISTS (
      SELECT 1 FROM study_note_messages m WHERE m.user_id=t.user_id AND m.thread_id=t.id
        AND strpos(lower(m.question || ' ' || m.answer),lower(${search}))>0))
    ORDER BY updated_at DESC,id LIMIT 21 OFFSET ${offset}` as Thread[]
}

export async function conversation(owner:number,id:string, before = 2147483647):Promise<Conversation | null> {
  const [row] = await sql`SELECT id,title,scope,anchor,turns,updated_at AS updated,
    (SELECT jsonb_agg(m ORDER BY seq DESC) FROM (
      SELECT seq,question,answer,sources,created_at AS created FROM study_note_messages
      WHERE user_id=t.user_id AND thread_id=t.id AND seq<${before} ORDER BY seq DESC LIMIT 20) m) AS messages
    FROM study_live_threads t WHERE user_id=${owner} AND id=${id}`
  return row ? {...row,messages:row.messages ?? []} as Conversation : null
}

export async function saveTurn(owner:number,scope:Scope,anchor:string|null,previous:Thread|null,question:string,answer:Answer) {
  const id = previous?.id ?? randomUUID()
  const prior = previous?.turns ?? 0
  // Compare-and-swap against the exact turn used as context. Never recreate a deleted thread.
  const [row] = await sql`WITH started AS (
      INSERT INTO study_note_threads (user_id,id,scope,anchor,title)
      SELECT ${owner},${id}::uuid,${scope},${anchor}::uuid,${question.slice(0,100)} WHERE ${prior}::int=0
      ON CONFLICT DO NOTHING RETURNING id,turns
    ), advanced AS (
      UPDATE study_note_threads SET turns=turns+1,updated_at=now()
      WHERE user_id=${owner} AND id=${id} AND turns=${prior} AND ${prior}::int>0
        AND scope=${scope} AND anchor IS NOT DISTINCT FROM ${anchor}::uuid RETURNING id,turns
    )
    INSERT INTO study_note_messages (user_id,thread_id,seq,question,answer,sources)
    SELECT ${owner},id,turns,${question},${answer.answer},${JSON.stringify(answer.sources)}::jsonb
    FROM (SELECT * FROM started UNION ALL SELECT * FROM advanced) t
    RETURNING seq,created_at AS created`
  return row ? { id, message:{ ...answer,question,seq:row.seq,created:row.created } as Turn } : null
}

export async function removeThread(owner:number,id:string,turns:number) {
  const [row] = await sql`DELETE FROM study_note_threads WHERE user_id=${owner} AND id=${id} AND turns=${turns} RETURNING id`
  return !!row
}

export async function preferences(owner:number):Promise<Settings> {
  const [settings] = await sql`SELECT goal,new_limit AS "newLimit",focus,weak_first AS "weakFirst"
    FROM study_review_settings WHERE user_id=${owner}`
  return settings ? settings as Settings : defaults
}

export async function setPreferences(owner:number,settings:Settings) {
  const {goal,newLimit,focus,weakFirst} = settings
  await sql`INSERT INTO study_review_settings (user_id,goal,new_limit,focus,weak_first)
    VALUES (${owner},${goal},${newLimit},${focus},${weakFirst})
    ON CONFLICT(user_id) DO UPDATE SET goal=EXCLUDED.goal,new_limit=EXCLUDED.new_limit,
    focus=EXCLUDED.focus,weak_first=EXCLUDED.weak_first`
}

export async function todayLog(owner:number,now:number) {
  const rows = await sql`SELECT note_id,card_key,bool_or(attempt=1) AS fresh FROM study_review_log l
    WHERE EXISTS(SELECT 1 FROM study_live_notes n WHERE n.user_id=l.user_id AND n.id=l.note_id) AND user_id=${owner} AND reviewed_at>=${new Date(dayStart(now)).toISOString()}::timestamptz
    AND reviewed_at<${new Date(dayStart(now)+86400000).toISOString()}::timestamptz
    GROUP BY note_id,card_key`
  return { seen:new Set(rows.map(row=>String(row.note_id)+row.card_key)), introduced:rows.filter(row=>row.fresh).length }
}
