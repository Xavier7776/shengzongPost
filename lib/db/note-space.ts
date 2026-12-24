import { createHash,randomBytes } from 'node:crypto'
import { attemptKeys, AUTH_RATE_POLICIES } from '@/lib/auth-rate-limit'
import { sql } from './_core'
import { getAdminAccountId } from '@/lib/auth'

export const guestCookie = 'study-visitor'
const digest = (value:string) => createHash('sha256').update(value).digest('hex')

export function visitorHash(request:Request) {
  const token = request.headers.get('cookie')?.split(';').map(c=>c.trim()).find(c=>c.startsWith(guestCookie+'='))?.slice(guestCookie.length+1)
  if (!token || !/^[a-f0-9]{64}$/.test(token)) return null
  return digest(token)
}

export async function noteOwner(request:Request) {
  const account = await getAdminAccountId()
  if (account) return account
  const hash = visitorHash(request)
  if (!hash) return null
  const [row] = await sql`SELECT id FROM study_note_spaces WHERE visitor_hash=${hash} AND id<0`
  return row ? Number(row.id) : null
}

// Consume both quotas and allocate the space atomically in one trip. A retry
// uses the same token and cannot create a second space.
export async function newVisitor(request:Request) {
  const token=randomBytes(32).toString('hex')
  const keys=attemptKeys(request,'note-guest','visitors')
  const {identityMax,ipMax,windowSeconds}=AUTH_RATE_POLICIES['note-guest']
  const [row]=await sql`WITH attempts AS (
    INSERT INTO auth_rate_limits (scope,subject_hash,window_started_at,hit_count)
      VALUES (${keys.account},${keys.accountHash},now(),1),(${keys.ip},${keys.ipHash},now(),1)
    ON CONFLICT (scope,subject_hash) DO UPDATE SET
      hit_count=CASE WHEN auth_rate_limits.window_started_at<=now()-make_interval(secs=>${windowSeconds})
        THEN 1 ELSE auth_rate_limits.hit_count+1 END,
      window_started_at=CASE WHEN auth_rate_limits.window_started_at<=now()-make_interval(secs=>${windowSeconds})
        THEN now() ELSE auth_rate_limits.window_started_at END
    RETURNING scope,hit_count
  ) INSERT INTO study_note_spaces (visitor_hash)
    SELECT ${digest(token)} FROM attempts
    HAVING count(*)=2 AND bool_and(hit_count<=CASE WHEN scope=${keys.account} THEN ${identityMax}::int ELSE ${ipMax}::int END)
    ON CONFLICT (visitor_hash) DO UPDATE SET visitor_hash=EXCLUDED.visitor_hash RETURNING id`
  return row ? {owner:Number(row.id),token} : null
}

export function aiEnabled(owner:number) {
  return owner>0 || process.env.NODE_ENV === 'development' || process.env.NOTES_GUEST_AI === 'true'
}
