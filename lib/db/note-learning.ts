import { createHash } from 'node:crypto'
import { sql } from './_core'
import type { Quiz } from '@/features/notes/model'
import { schedule, type PlanCard } from '@/features/notes/workspace'
import { preferences, todayLog } from './note-workspace'
import { interval, type Grade } from '@/features/notes/learning'
import { plain } from '@/features/notes/organize'

export type Material = { id: string; title: string; folder: string; text: string; linked: boolean; revision: number }

// Restrict retrieval to the authenticated library. Never read screenshot data for text queries.
export async function library(owner: number, active: string | null, only = false): Promise<Material[]> {
  const rows = await sql`SELECT id,title,folder,body,revision,
    EXISTS(SELECT 1 FROM study_note_links l WHERE l.user_id=n.user_id AND
      ((l.first_id=${active}::uuid AND l.second_id=n.id) OR (l.second_id=${active}::uuid AND l.first_id=n.id))) AS linked
    FROM study_live_notes n WHERE user_id=${owner} AND (NOT ${only}::boolean OR id=${active}::uuid)
    ORDER BY updated_at DESC`
  return rows.map(n => ({ id:n.id, title:n.title, folder:n.folder, text:plain(n.body).trim(), revision:n.revision, linked:n.linked }))
}

export async function linkNotes(owner: number, a: string, b: string, enabled: boolean) {
  const [first,second] = [a.toLowerCase(), b.toLowerCase()].sort()
  if (first === second) return false
  if (!enabled) {
    await sql`DELETE FROM study_note_links WHERE user_id=${owner} AND first_id=${first} AND second_id=${second}`
    return true
  }
  const [row] = await sql`INSERT INTO study_note_links (user_id,first_id,second_id)
    SELECT a.user_id,a.id,b.id FROM study_live_notes a JOIN study_live_notes b ON a.user_id=b.user_id
    WHERE a.user_id=${owner} AND a.id=${first} AND b.id=${second}
    ON CONFLICT (user_id,first_id,second_id) DO UPDATE SET first_id=EXCLUDED.first_id RETURNING first_id`
  return !!row
}

export function cardKey(q: Quiz) {
  return createHash('sha256').update(JSON.stringify([q.question.trim(),q.answer.trim()])).digest('hex')
}

export async function deck(owner: number, active: string | null, now = Date.now(),unlimited = false) {
  const [settings,log,rows] = await Promise.all([preferences(owner),todayLog(owner,now),sql`SELECT id,title,folder,quiz,
    (SELECT jsonb_object_agg(card_key,jsonb_build_object('minutes',interval_minutes,'attempts',attempts,
        'weak',COALESCE((SELECT rating <> 'good' FROM study_review_log l WHERE l.user_id=r.user_id
          AND l.note_id=r.note_id AND l.card_key=r.card_key AND l.attempt=r.attempts), interval_minutes<=1440),'due',
        floor(extract(epoch FROM due_at)*1000))) FROM study_note_reviews r
      WHERE r.user_id=n.user_id AND r.note_id=n.id) AS progress
    FROM study_live_notes n WHERE user_id=${owner} AND (${active}::uuid IS NULL OR id=${active}::uuid)
    AND jsonb_array_length(quiz)>0 ORDER BY updated_at DESC`])
  const cards: PlanCard[] = []
  for (const row of rows) {
    const seen = new Set<string>()
    for (const q of row.quiz as Quiz[]) {
      const key = cardKey(q)
      if (seen.has(key)) continue
      seen.add(key)
      const progress = row.progress?.[key] ?? { minutes:0, attempts:0, due:0, weak:false }
      cards.push({ question:q.question, answer:q.answer, key, id:row.id, title:row.title, folder:row.folder, ...progress })
    }
  }
  return schedule(cards,settings,log.seen,log.introduced,now,unlimited || !!active)
}

export async function gradeCard(owner: number, id: string, key: string, attempts: number, grade: Grade) {
  const [note] = await sql`SELECT n.quiz,n.revision,COALESCE(r.interval_minutes,0) AS minutes,
    COALESCE(r.attempts,0) AS attempts FROM study_live_notes n LEFT JOIN study_note_reviews r
    ON r.user_id=n.user_id AND r.note_id=n.id AND r.card_key=${key} WHERE n.user_id=${owner} AND n.id=${id}`
  if (!note || attempts !== note.attempts || !(note.quiz as Quiz[]).some(q => cardKey(q) === key)) return false
  const minutes = interval(note.minutes,grade)
  const [result] = await sql`WITH graded AS (INSERT INTO study_note_reviews AS r (user_id,note_id,card_key,interval_minutes,due_at)
    SELECT user_id,id,${key},${minutes},now()+${minutes}::integer * interval '1 minute' FROM study_live_notes
    WHERE user_id=${owner} AND id=${id} AND revision=${note.revision}
    ON CONFLICT (user_id,note_id,card_key) DO UPDATE SET interval_minutes=EXCLUDED.interval_minutes,
      attempts=r.attempts+1, due_at=EXCLUDED.due_at
    WHERE r.attempts=${attempts} AND r.due_at <= now()
    RETURNING user_id,note_id,card_key,attempts)
    INSERT INTO study_review_log (user_id,note_id,card_key,attempt,rating)
    SELECT user_id,note_id,card_key,attempts,${grade} FROM graded RETURNING attempt`
  return !!result
}
