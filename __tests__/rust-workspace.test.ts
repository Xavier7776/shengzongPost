// @vitest-environment node
import { NextRequest } from 'next/server'
import { beforeEach, expect, it, vi } from 'vitest'
import { defaultPlan } from '@/features/study-plan/model'
import { parseIdentifiedEntry } from '@/features/study-records/model'
import { GET as records, POST as write } from '@/app/api/admin/study-records/route'
import { GET as plan, PUT as save } from '@/app/api/admin/study-plan/route'

const db = vi.hoisted(() => ({
  getAdminAccountId: vi.fn(), insertStudyRecords: vi.fn(), updateStudyRecord: vi.fn(),
  deleteStudyRecord: vi.fn(), listStudyRecords: vi.fn(), loadStudyPlan: vi.fn(), saveStudyPlan: vi.fn(),
}))
vi.mock('@/lib/auth', () => db)
vi.mock('@/lib/db/study-records', () => db)
vi.mock('@/lib/db/study-plans', () => db)

const entry = {
  id: 'web:abc', recordedAt: 100, title: '  笔记  ', track: 'ai', outcome: 'hinted',
  minutes: 30, note: '学习记录', review: false, date: '2028-02-29',
}
const request = (data: unknown, method = 'POST') => new NextRequest('https://blog.test/api/admin/study', {
  method, headers: { origin: 'https://blog.test' }, body: JSON.stringify(data),
})
beforeEach(() => {
  vi.resetAllMocks()
  db.getAdminAccountId.mockResolvedValue(8)
  db.listStudyRecords.mockResolvedValue([entry])
  db.loadStudyPlan.mockResolvedValue(null)
})
it('uses an authenticated administrator for every read and write', async () => {
  db.getAdminAccountId.mockResolvedValue(null)
  for (const response of [await records(), await plan(), await save(request({}, 'PUT')), await write(request({}))]) {
    expect(response.status).toBe(401)
    expect(response.headers.get('cache-control')).toBe('private, no-store')
  }
  expect(db.listStudyRecords).not.toHaveBeenCalled()
  expect(db.saveStudyPlan).not.toHaveBeenCalled()
})
it('does not copy extra client fields and accepts Android IDs only on import', async () => {
  expect(await (await records()).json()).toEqual({ records: [entry] })
  const normalized = parseIdentifiedEntry(entry)
  expect((await write(request({ type: 'create', entry: { ...entry, user_id: 9 } }))).status).toBe(200)
  expect(db.insertStudyRecords).toHaveBeenCalledWith(8, [normalized])
  const mobile = { ...entry, id: 'android:42' }
  expect((await write(request({ type: 'create', entry: mobile }))).status).toBe(400)
  db.insertStudyRecords.mockResolvedValue([mobile])
  const imported = await write(request({ type: 'import', records: [mobile] }))
  expect(await imported.json()).toEqual({ inserted: 1 })
  expect(db.insertStudyRecords).toHaveBeenLastCalledWith(8, [parseIdentifiedEntry(mobile)], true)
})
it('does not overwrite a newer record or plan', async () => {
  db.updateStudyRecord.mockResolvedValue(null)
  db.deleteStudyRecord.mockResolvedValue(false)
  db.saveStudyPlan.mockResolvedValue(null)
  for (const type of ['update', 'delete']) {
    expect((await write(request({ type, id: entry.id, revision: 2, entry }))).status).toBe(409)
  }
  const snapshot = defaultPlan('2026-01-01')
  expect(await (await plan()).json()).toEqual({ plan: null })
  expect((await save(request({ revision: 2, snapshot }, 'PUT'))).status).toBe(409)
  expect(db.saveStudyPlan).toHaveBeenCalledWith(8, snapshot, 2)
  expect((await save(request({ revision: '2', snapshot }, 'PUT'))).status).toBe(400)
  expect((await save(request({ revision: 0, snapshot: { ...snapshot, days: { bad: null } } }, 'PUT'))).status).toBe(400)
  expect(db.saveStudyPlan).toHaveBeenCalledTimes(1)
})
it('rejects an entire batch when an entry is invalid', async () => {
  for (const invalid of [{ minutes: 0 }, { date: '2026-02-29' }, { title: '💡'.repeat(81) }]) {
    const response = await write(request({ type: 'import', records: [entry, { ...entry, ...invalid }] }))
    expect(response.status).toBe(400)
  }
  expect(db.insertStudyRecords).not.toHaveBeenCalled()
})
