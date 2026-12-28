import { activateDesk } from './cache'
import { mergeRows, revisions, type Delta, type Home } from './delta'
import type { Saved } from '../notes/model'
import type { Question } from '../questions/model'

export class SessionChanged extends Error {}

async function read<T>(owner: number, params: object, signal?: AbortSignal) {
  const response = await fetch('/api/admin/desk-read', {
    method: 'POST', signal, cache: 'no-store', headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ owner, ...params }),
  })
  if (response.status === 401) {
    void activateDesk(null)
    throw new SessionChanged()
  }
  if (!response.ok) throw Error('暂时无法读取工作台。')
  const result: { owner: number; data: T } = await response.json()
  if (result.owner !== owner) throw new SessionChanged()
  return result
}

export async function readHome(owner: number, base: Home | undefined, signal: AbortSignal) {
  const { owner: id, data } = await read<{ plan?: Home['plan']; records: Delta<Home['records'][number]> }>(
    owner, { view: 'home', known: revisions(base?.records ?? []), revision: base?.plan?.revision }, signal)
  return { owner: id, plan: data.plan === undefined ? base?.plan ?? null : data.plan,
    records: mergeRows(base?.records ?? [], data.records) }
}

export async function readNote(owner: number, note: string, revision = 0) {
  const { data } = await read<{ revision: number | null; note: Saved | null }>(owner, { view: 'note', note, revision })
  if (!data.revision) throw Error('找不到笔记，请刷新目录。')
  return data.note
}

export async function readBank(owner: number, base: Question[], signal: AbortSignal) {
  const { data } = await read<Delta<Question>>(owner, { view: 'bank', known: revisions(base) }, signal)
  return mergeRows(base, data)
}
