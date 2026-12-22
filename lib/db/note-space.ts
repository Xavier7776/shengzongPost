import { createHash,randomBytes } from 'node:crypto'
import { sql } from './_core'
import { getAdminAccountId } from '@/lib/auth'

export const guestCookie = 'study-visitor'
const digest = (value:string) => createHash('sha256').update(value).digest('hex')

export async function noteOwner(request:Request) {
  const account = await getAdminAccountId()
  if (account) return account
  const token = request.headers.get('cookie')?.split(';').map(c=>c.trim()).find(c=>c.startsWith(guestCookie+'='))?.slice(guestCookie.length+1)
  if (!token || !/^[a-f0-9]{64}$/.test(token)) return null
  const [row] = await sql`SELECT id FROM study_note_spaces WHERE visitor_hash=${digest(token)} AND id<0`
  return row ? Number(row.id) : null
}

export async function registerAccount(id:number) {
  await sql`INSERT INTO study_note_spaces (id,account_id) VALUES (${id},${id}) ON CONFLICT DO NOTHING`
}

export async function newVisitor() {
  const token = randomBytes(32).toString('hex')
  const [row] = await sql`INSERT INTO study_note_spaces (visitor_hash) VALUES (${digest(token)}) RETURNING id`
  return { owner:Number(row.id),token }
}

export function aiEnabled(owner:number) {
  return owner>0 || process.env.NODE_ENV === 'development' || process.env.NOTES_GUEST_AI === 'true'
}
