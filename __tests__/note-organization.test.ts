// @vitest-environment node
import { NextRequest } from 'next/server'
import { POST } from '@/app/api/admin/notes/inbox/route'
import { readFileSync } from 'node:fs'
import { randomUUID } from 'node:crypto'
import sharp from 'sharp'
import { PGlite } from '@electric-sql/pglite'
import { afterAll, beforeAll, expect, it, vi } from 'vitest'
import { fingerprint } from '@/lib/ai/note-image'
import { blank, type Analysis } from '@/features/notes/model'
import { mergeDraft, plain, proposal } from '@/features/notes/organize'
import { loadNote, writeNote } from '@/lib/db/study-notes'
import { candidates, duplicateImage, fileCapture, history, inbox, restoreVersion, savePlan, stageImage } from '@/lib/db/study-captures'

const { sql } = vi.hoisted(() => ({ sql: vi.fn() }))
vi.mock('@/lib/auth', () => ({ getAdminAccountId: async () => 3 }))
vi.mock('@/lib/auth-rate-limit', () => ({ allowAuthAttempt: async () => true }))
vi.mock('@/lib/db/_core', () => ({ sql }))
const db = new PGlite()
beforeAll(async () => {
  await db.exec('CREATE TABLE users(id int PRIMARY KEY); INSERT INTO users VALUES (3),(4);')
  for (const name of ['064_study_notes','065_study_captures','066_study_learning','067_study_workspace','068_study_home','069_study_tags','070_study_recovery']) {
    await db.exec(readFileSync('supabase/migrations/' + name + '.sql', 'utf8'))
  }
  await db.exec('INSERT INTO study_note_spaces (id,account_id) VALUES (3,3),(4,4)')
  sql.mockImplementation(async (parts: TemplateStringsArray, ...params: unknown[]) => {
    const query = parts.reduce((out, part, i) => out + (i ? '$' + i : '') + part, '')
    return (await db.query(query, params)).rows
  })
}, 30000)
afterAll(async () => { await db.close() })

const title = 'GPIO 开漏输出'
const a: Analysis = { title, folder: 'STM32', summary: '开漏输出需要上拉', heading: '应用',
  points: ['使用上拉电阻。', '高电平为 3.3 V'], code: 'delay(5);', explanation: '对比', uncertain: '',
  quiz: [{ question: '开漏是什么？', answer: '一种输出模式' }] }
const id = randomUUID()
const options = [{ id, title, folder: 'STM32', excerpt: '使用上拉电阻。', revision: 6 }]

it('routes only explicit, confident matches and keeps uncertain or duplicate material for review', () => {
  const decide = (patch: object) => proposal(JSON.stringify({ ...a, relation:'merge', match:1, confidence:'high', ...patch }), options, null)
  expect(decide({})).toMatchObject({ action:'merge', target:id, revision:6 })
  expect(decide({ relation:'new', title:'二分查找', match:0 })).toMatchObject({ action:'new', target:null })
  for (const patch of [{ confidence:'low' },{ match:99 },{ uncertain:'数字不清' },{ relation:'new', match:0 }])
    expect(decide(patch)?.action).toBe('review')
  expect(decide({ relation:'duplicate' })?.action).toBe('duplicate')
  const fixed = { ...a, relation:'new', match:0 }
  expect(proposal(JSON.stringify({ ...fixed, confidence:'low' }), options, id)?.action).toBe('review')
  expect(proposal(JSON.stringify({ ...fixed, confidence:'high' }), options, id)?.action).toBe('merge')
  expect(proposal('malformed', options, null)).toBeNull()
})

it('removes repeated facts and questions while preserving original edits, changed numbers and code', () => {
  const first = mergeDraft(null, a, '1234')
  const again = mergeDraft(first, a, '5678')
  expect(again).toEqual(first)
  const next = mergeDraft(first, { ...a, points:['使用上拉电阻','高电平为 5 V'], code:'delay(6);', title:'新标题' }, 'abcd')
  expect(next.title).toBe(title)
  expect(plain(next.body)).toContain('高电平为 5 V')
  expect(plain(next.body)).toContain('delay(6);')
  expect(plain(next.body).match(/使用上拉电阻/g)).toHaveLength(1)
  expect(next.quiz).toEqual(a.quiz)
})

it('skips metadata changes but preserves pixel differences and rejects mislabeled uploads', async () => {
  async function png(red: number, compressionLevel: number) {
    const bytes = await sharp({ create: { width:24, height:12, channels:3, background:{ r:red,g:10,b:12 } } })
      .png({ compressionLevel }).toBuffer()
    return 'data:image/png;base64,' + bytes.toString('base64')
  }
  const original = await png(120,1)
  const key = await fingerprint(original)
  expect(key).toBeTruthy()
  expect(await fingerprint(await png(120,9))).toEqual(key)
  expect(await fingerprint(await png(121,9))).not.toEqual(key)
  expect(await fingerprint(original.replace('png','jpeg'))).toBeNull()
})

it('atomically merges, guards team boundaries and restores prior versions without dropping originals', async () => {
  const manual = { ...blank(), title, folder:'STM32' }
  await writeNote(3,id,0,manual)
  const imageId = randomUUID()
  const first = await stageImage(3,imageId,'source','same')
  expect((await stageImage(3,randomUUID(),'other encoding','same')).id).toBe(first.id)
  expect(await inbox(4)).toEqual([])
  const draft = mergeDraft(manual,a,imageId)
  expect(await fileCapture(3,imageId,id,99,draft)).toBeUndefined()
  expect(await fileCapture(4,imageId,id,1,draft)).toBeUndefined()
  expect(await inbox(3)).toHaveLength(1)
  expect((await fileCapture(3,imageId,id,1,draft)).revision).toBe(2)
  expect(await inbox(3)).toEqual([])
  expect(await duplicateImage(3,'same','source')).toMatchObject({id})
  expect(await duplicateImage(4,'same','source')).toBeUndefined()
  expect(await loadNote(4,id)).toBeNull()
  expect(await fileCapture(3,imageId,id,2,draft)).toBeUndefined()
  expect((await candidates(3,null,id))[0].excerpt).toContain('开漏输出')
  expect(await candidates(3,null,id,true)).toEqual([])
  expect(await candidates(3,id,null,true)).toHaveLength(1)
  expect(await history(3,id)).toHaveLength(1)
  expect(await restoreVersion(3,id,1,1)).toBeUndefined()
  await restoreVersion(3,id,2,1)
  expect(await loadNote(3,id)).toMatchObject({ revision:3, body:manual.body, images:[imageId] })
  expect(await history(3,id)).toHaveLength(2)
  await restoreVersion(3,id,3,2)
  expect(await loadNote(3,id)).toMatchObject({ body:draft.body, revision:4 })
})

it('requires confirmation after an edit or uncertain match and keeps the edited text', async () => {
  const imageId = randomUUID()
  const target = randomUUID()
  const post = (patch: object) => POST(new NextRequest('https://example.org/api/admin/notes/inbox', {
    method:'POST', body:JSON.stringify({ type:'apply', imageId, target, owner:3, ...patch }),
  }))
  await stageImage(3,imageId,'sample','unique-2')
  await writeNote(3,target,0,blank())
  await savePlan(3,imageId,{ analysis:a, action:'merge', target, revision:1, reason:'' })
  const edited = { ...blank(), title:'我的标题' }
  await writeNote(3,target,1,edited)
  expect((await post({})).status).toBe(409)
  await savePlan(3,imageId,{ analysis:a, action:'duplicate', target, revision:2, reason:'' })
  expect((await post({})).status).toBe(409)
  expect((await post({ owner:4, manual:true })).status).toBe(401)
  const result = await post({ manual:true })
  expect(result.status).toBe(200)
  expect((await result.json()).note).toMatchObject({ title:edited.title, images:[imageId], revision:3 })
  expect((await post({ manual:true })).status).toBe(409)
})

it('saves originals without an AI plan and does not create merge history for raw attachments', async () => {
  const keep = async (target: string | null, revision: number) => {
    const imageId = randomUUID()
    await stageImage(3,imageId,'sample',imageId)
    const result = await POST(new NextRequest('https://example.org/api/admin/notes/inbox', {
      method:'POST', body:JSON.stringify({ type:'keep', owner:3, imageId, target, revision, folder:'课程' }),
    }))
    expect(result.status).toBe(200)
    return (await result.json()).note
  }
  const first = await keep(null,0)
  expect(first.folder).toEqual('课程')
  expect((await keep(first.id,first.revision)).images).toHaveLength(2)
  expect(await history(3,first.id)).toEqual([])
})
