import { parseStudyPlan } from '@/features/study-plan/model'
import type { SavedEntry } from '@/features/study-records/model'
import type { Delta } from '@/features/desk/delta'
import type { Saved } from '@/features/notes/model'
import type { User } from './users'
import { sql } from './_core'

export async function loadDeskNote(owner: number, id: string, revision: number) {
  const [row] = await sql`SELECT u.id, u.email, u.password, u.role, n.revision,
    CASE WHEN n.revision <> ${revision} THEN json_build_object(
      'id', n.id, 'revision', n.revision, 'title', n.title, 'folder', n.folder, 'body', n.body, 'quiz', n.quiz,
      'images', ARRAY(SELECT i.id FROM study_note_images i WHERE i.user_id = u.id AND i.note_id = n.id
        AND i.removed_at IS NULL ORDER BY i.created_at, i.id)
    ) END AS note
    FROM users u LEFT JOIN study_live_notes n ON n.user_id = u.id AND n.id = ${id}
    WHERE u.id = ${owner} AND u.role = 'admin'`
  if (!row) return null
  const { note, revision: current, ...account } = row
  return {
    account: account as Pick<User, 'id' | 'email' | 'password' | 'role'>,
    data: { revision: current as number | null, note: note as Saved | null },
  }
}

// The account is consumed by NextAuth only. No content leaves the route until
// the JWT, email, password stamp and current role have all been checked.
export async function loadDeskHome(id: number, known: Record<string, number>, revision: number) {
  const [row] = await sql`SELECT u.id, u.email, u.password, u.role, p.revision,
    CASE WHEN p.revision <> ${revision} THEN p.snapshot END AS snapshot,
    (SELECT json_build_object(
      'order', coalesce(json_agg(r.id), '[]'::json),
      'changes', coalesce(json_agg(r) FILTER (
        WHERE (${JSON.stringify(known)}::jsonb ->> r.id) IS DISTINCT FROM r.revision::text
      ), '[]'::json))
      FROM (SELECT id, study_date::text AS date, title, track, minutes, outcome, note, review,
        recorded_at AS "recordedAt", revision FROM study_records
        WHERE user_id = u.id AND NOT sync_removed
        ORDER BY study_date DESC, recorded_at DESC, id DESC) r
    ) AS records
    FROM users u LEFT JOIN study_plans p ON p.user_id = u.id
    WHERE u.id = ${id} AND u.role = 'admin'`
  if (!row) return null
  const { records, snapshot, revision: current, ...account } = row
  const plan = !current ? null : current === revision ? undefined : parseStudyPlan(snapshot)
  if (current && current !== revision && !plan) throw Error('Invalid stored study plan')
  return {
    account: account as Pick<User, 'id' | 'email' | 'password' | 'role'>,
    data: { records: records as Delta<SavedEntry>, plan: plan ? { snapshot: plan, revision: current } : plan },
  }
}
