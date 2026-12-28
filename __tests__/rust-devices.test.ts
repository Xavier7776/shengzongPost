// @vitest-environment node
import { PGlite } from '@electric-sql/pglite'
import { readFileSync } from 'node:fs'
import { NextRequest } from 'next/server'
import { afterAll, beforeAll, expect, it, vi } from 'vitest'
import { POST as mobile } from '@/app/api/study-sync/route'
import { POST as manage, GET as status } from '@/app/api/admin/study-sync/route'
import { listStudyRecords } from '@/lib/db/study-records'

const { sql, actor } = vi.hoisted(() => ({ sql: vi.fn(), actor: vi.fn() }))
vi.mock('@/lib/db/_core', () => ({ sql }))
vi.mock('@/lib/auth', () => ({ getAdminAccountId: actor }))

const db = new PGlite()
const request = (data: unknown, token?: string) => new NextRequest('https://study.example/api/study-sync', {
  method: 'POST', body: JSON.stringify(data), headers: {
    'Content-Type': 'application/json', origin: 'https://study.example',
    ...(token ? { authorization: 'Bearer ' + token } : {}),
  },
})

beforeAll(async () => {
  await db.exec("CREATE TABLE users(id int PRIMARY KEY, role text); INSERT INTO users VALUES (1,'admin'),(2,'admin')")
  for (const file of ['058_study_records', '059_study_device_sync']) {
    await db.exec(readFileSync('supabase/migrations/' + file + '.sql', 'utf8'))
  }
  sql.mockImplementation(async (parts: TemplateStringsArray, ...params: unknown[]) => {
    const query = parts.reduce((out, part, i) => out + (i ? '$' + i : '') + part, '')
    return (await db.query(query, params)).rows
  })
}, 20000)
afterAll(async () => { await db.close() })

async function pair(name: string) {
  const grant = await (await manage(request({ action: 'pair' }))).json()
  expect(grant.expiresInMinutes).toBe(10)
  const body = { action: 'pair', code: grant.code, name }
  const { token } = await (await mobile(request(body))).json()
  expect(typeof token).toBe('string')
  expect((await mobile(request(body))).status).toBe(401)
  return token as string
}

it('keeps device enrollment and status private', async () => {
  actor.mockResolvedValue(null)
  expect((await manage(request({ action: 'pair' }))).status).toBe(401)
  expect((await status()).headers.get('cache-control')).toBe('private, no-store')
  expect((await status()).status).toBe(401)
  expect((await mobile(request({ action: 'pair', code: 'expired', name: 'phone' }))).status).toBe(400)
})

it('imports once, isolates accounts and invalidates a replaced or revoked device', async () => {
  actor.mockResolvedValue(1)
  const old = await pair('phone')
  const row = { id: 'abc', unitId: 'java-23-read', outcome: 'HINTED', timestamp: 1,
    date: '2026-12-28', minutes: 45, note: '读书', review: false }
  const batch = { action: 'records', records: [row], userId: 2 }
  const upload = (token: string) => mobile(request(batch, token))
  expect(await (await upload(old)).json()).toEqual({ received: 1, inserted: 1 })
  expect(await (await upload(old)).json()).toEqual({ received: 1, inserted: 0 })
  expect(await listStudyRecords(1)).toMatchObject([{ id: 'android:abc', track: 'ai', outcome: 'hinted' }])
  expect(await listStudyRecords(2)).toEqual([])
  const replacement = await pair('  tablet  ')
  expect((await upload(old)).status).toBe(401)
  expect(await (await status()).json()).toMatchObject({ device: { name: 'tablet' } })
  expect((await mobile(request({ action: 'records', records: Array(201).fill(row) }, replacement))).status).toBe(400)
  expect((await upload(replacement)).status).toBe(200)
  expect((await manage(request({ action: 'revoke' }))).status).toBe(200)
  expect((await upload(replacement)).status).toBe(401)
  expect(await (await status()).json()).toEqual({ device: null })
})
