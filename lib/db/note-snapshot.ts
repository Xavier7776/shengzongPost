import type { Entry, Saved } from '@/features/notes/model'
import type { Pending } from '@/features/notes/organize'
import type { Attempt, Digest } from '@/features/notes/insights'
import { day, dayStart, type Edge, type Settings } from '@/features/notes/workspace'
import type { User } from './users'
import { sql } from './_core'

export const recentCount=10
type Row=Entry & Pick<Saved,'body'|'quiz'|'revision'> & {finished:number|null;images?:string[]}
type Study={
  history: (Pick<Attempt,'id'|'key'|'rating'> & {at:string})[]|null
  links: Edge[]|null
  settings: Settings|null
  today: {id:string;key:string;fresh:boolean}[]|null
  reviews: {id:string;key:string;due:number;attempts:number}[]|null
  cache: {fingerprint:string;content:Digest;generated_at:string}|null
}
export type Snapshot={owner:number;notes:Row[]|null;pending:Pending[]|null;study:Study|null}

// A session may supply a signed positive account ID or a guest token hash.
// Check the live role in the same statement as the private read and account
// registration. Only internal insights calls have an already verified guest ID.
type Mode = 'home' | 'library' | 'insights'
type Account = Pick<User, 'id' | 'email' | 'password' | 'role'>

export async function readSnapshot(owner:number|null,hash:string|null,mode:Mode) {
  return (await querySnapshot(owner,hash,mode,false))?.snapshot
}

// A signed JWT still needs a live email, role and password check. This lookup
// never creates a workspace. First-time registration happens after validation.
export async function lookupNotebook(id:number, mode:'home'|'library') {
  return querySnapshot(id,null,mode,true)
}

async function querySnapshot(owner:number|null,hash:string|null,mode:Mode,lookup:boolean) {
  const study=mode==='home'||mode==='insights'
  const session=mode==='home'||mode==='library'
  const directory=mode!=='insights'
  const start=dayStart(Date.now())
  const [result]=await sql`WITH space AS (
    SELECT id FROM users WHERE id=${owner} AND id>0 AND role='admin'
    UNION ALL
    SELECT id FROM study_note_spaces WHERE id<0 AND (
      (${owner}::integer IS NULL AND visitor_hash=${hash})
      OR (${!session} AND id=${owner})
    )
  ), registered AS (
    INSERT INTO study_note_spaces (id,account_id)
      SELECT id,id FROM space WHERE ${session && !lookup}::boolean AND id>0 ON CONFLICT DO NOTHING
  )
  SELECT s.id AS owner,
    CASE WHEN ${lookup} THEN (SELECT json_build_object('id',id,'email',email,'role',role,'password',password)
      FROM users WHERE id=s.id) END AS account,
    CASE WHEN ${lookup} THEN EXISTS(SELECT 1 FROM study_note_spaces WHERE id=s.id) END AS registered,
    (SELECT json_agg(item) FROM (
      SELECT n.id,n.title,n.folder,n.revision,n.updated_at AS updated,
        CASE WHEN ${directory} THEN n.tags END AS tags,
        CASE WHEN ${study} THEN p.revision END AS finished,
        CASE WHEN ${directory} THEN (SELECT i.id FROM study_note_images i
          WHERE i.user_id=s.id AND i.note_id=n.id AND i.removed_at IS NULL ORDER BY i.created_at,i.id LIMIT 1) END AS cover,
        CASE WHEN ${session} AND n.pos=1 THEN ARRAY(SELECT i.id FROM study_note_images i
          WHERE i.user_id=s.id AND i.note_id=n.id AND i.removed_at IS NULL ORDER BY i.created_at,i.id) END AS images,
        CASE WHEN ${study} OR (${session} AND n.pos=1) THEN n.quiz END AS quiz,
        CASE WHEN n.pos<=${study?recentCount:1} THEN n.body END AS body
      FROM (SELECT id,title,folder,revision,tags,body,quiz,updated_at,
        row_number() OVER (ORDER BY updated_at DESC,id) AS pos FROM study_live_notes WHERE user_id=s.id) n
      LEFT JOIN study_path_progress p ON ${study} AND p.user_id=s.id AND p.note_id=n.id
      ORDER BY n.updated_at DESC,n.id
    ) item) AS notes,
    CASE WHEN ${session} THEN (SELECT json_agg(json_build_object('id',id,'plan',plan) ORDER BY created_at)
      FROM study_note_inbox WHERE user_id=s.id) END AS pending,
    CASE WHEN ${study} THEN json_build_object(
      'history',(SELECT json_agg(h) FROM (SELECT note_id AS id,card_key AS key,rating,reviewed_at AS at
        FROM study_review_log WHERE user_id=s.id AND reviewed_at>now()-interval '30 days'
        ORDER BY reviewed_at DESC LIMIT 2000) h),
      'links',(SELECT json_agg(json_build_object('a',l.first_id,'b',l.second_id))
        FROM study_note_links l JOIN study_live_notes a ON a.user_id=l.user_id AND a.id=l.first_id
        JOIN study_live_notes b ON b.user_id=l.user_id AND b.id=l.second_id WHERE l.user_id=s.id),
      'settings',(SELECT json_build_object('goal',goal,'newLimit',new_limit,'focus',focus,'weakFirst',weak_first)
        FROM study_review_settings WHERE user_id=s.id),
      'today',(SELECT json_agg(t) FROM (SELECT l.note_id AS id,l.card_key AS key,bool_or(l.attempt=1) AS fresh
        FROM study_review_log l JOIN study_live_notes n ON n.user_id=l.user_id AND n.id=l.note_id
        WHERE l.user_id=s.id AND l.reviewed_at>=${new Date(start).toISOString()}::timestamptz
          AND l.reviewed_at<${new Date(start+day).toISOString()}::timestamptz GROUP BY l.note_id,l.card_key) t),
      'reviews',(SELECT json_agg(json_build_object('id',r.note_id,'key',r.card_key,'attempts',r.attempts,
          'due',floor(extract(epoch FROM r.due_at)*1000)))
        FROM study_note_reviews r JOIN study_live_notes n ON n.user_id=r.user_id AND n.id=r.note_id
        WHERE r.user_id=s.id AND jsonb_array_length(n.quiz)>0),
      'cache',(SELECT json_build_object('fingerprint',fingerprint,'content',content,'generated_at',generated_at)
        FROM study_insights WHERE user_id=s.id)
    ) END AS study
  FROM space s`
  if (!result) return
  const { account, registered, ...snapshot } = result
  return { account: account as Account | null, registered: Boolean(registered), snapshot: snapshot as Snapshot }
}

// Explicitly project the client directory. Quiz answers, activity, and body
// excerpts used for ranking must never leak into the session's entries.
export function directory(snapshot:Snapshot) {
  const rows=snapshot.notes??[]
  const entries:Entry[]=rows.map(({id,title,folder,tags,revision,updated,cover})=>({
    id,title,folder,tags,revision,updated:new Date(updated).toISOString(),cover:cover??undefined,
  }))
  const n=rows[0]
  const initial:Saved|null=n?.images?{
    id:n.id,title:n.title,folder:n.folder,revision:n.revision,images:n.images,body:n.body,quiz:n.quiz,
  }:null
  return {owner:snapshot.owner,entries,initial,pending:snapshot.pending??[]}
}
