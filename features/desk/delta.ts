import type { SavedEntry } from '../study-records/model'
import type { SavedPlan } from '../study-plan/model'

export type Home = { plan: SavedPlan | null; records: SavedEntry[] }
type Row = { id: string; revision?: number }
export type Delta<T> = { order: string[]; changes: T[] }

export function revisions(rows: Row[]) {
  // Fall back to a full read if the manifest would exceed the request budget.
  if (rows.length > 5000) return {}
  return Object.fromEntries(rows.map(row => [row.id, row.revision]))
}

export function manifest(value: unknown): Record<string, number> {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return {}
  const entries = Object.entries(value)
  if (entries.length > 5000 || entries.some(([key, rev]) =>
    key.length > 128 || !Number.isSafeInteger(rev) || rev < 1)) return {}
  return Object.fromEntries(entries)
}

// Server order doubles as the list of surviving IDs, including after a deletion.
export function mergeRows<T extends Row>(base: T[], { order, changes }: Delta<T>) {
  const rows = new Map(base.map(row => [row.id, row]))
  for (const row of changes) rows.set(row.id, row)
  return order.map(id => {
    const row = rows.get(id)
    if (!row) throw Error('本地数据不完整，请刷新重试。')
    return row
  })
}
