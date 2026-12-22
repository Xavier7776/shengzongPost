import { beforeEach, afterEach, expect, it, vi } from 'vitest'
import { NextRequest } from 'next/server'
import sharp from 'sharp'
import { getAdminAccountId } from '@/lib/auth'
import { readImage, writeNote } from '@/lib/db/study-notes'
import { POST, GET } from '@/app/api/admin/notes/route'
import { POST as analyze } from '@/app/api/admin/notes/analyze/route'
import { blank, blocks, isDraft, parseAnalysis, type Analysis } from '@/features/notes/model'

vi.mock('@/lib/db/_core', () => ({ sql: vi.fn() }))
vi.mock('@/lib/auth', () => ({ getAdminAccountId: vi.fn() }))
vi.mock('@/lib/auth-rate-limit', () => ({ allowAuthAttempt: vi.fn(async () => true) }))
vi.mock('@/lib/db/study-notes', () => ({ readImage: vi.fn(), writeNote: vi.fn() }))

const id = '11111111-3333-4444-9999-111111111111'
const imageId = '11111111-3333-4444-9999-222222222222'
const url = 'https://example.org/api/admin/notes?id=' + id + '&imageId=' + imageId
const post = (patch: object, origin = 'https://example.org') => new NextRequest(url, {
  method: 'POST', headers: { origin }, body: JSON.stringify({
    owner: 3, type: 'save', id, imageId, revision: 0, draft: blank(), style: '讲透原理', context: '已有笔记', ...patch,
  }),
})
const a: Analysis = { title: 'GPIO', folder: 'STM32', summary: '示例', heading: '重点', points: ['要点'],
  code: 'print("<img>")', explanation: '说明', uncertain: '', quiz: [{ question: 'Q', answer: 'A' }] }
beforeEach(() => {
  vi.clearAllMocks()
  vi.stubEnv('OPENCODE_GO_API_KEY', 'unit-test-only')
  vi.mocked(getAdminAccountId).mockResolvedValue(3)
})
afterEach(() => { vi.unstubAllEnvs(); vi.unstubAllGlobals() })

it('limits private writes and reads to the current owner and rejects cross-site requests', async () => {
  expect((await POST(post({}, 'https://other.org'))).status).toBe(403)
  expect((await POST(post({ owner: 8 }))).status).toBe(401)
  vi.mocked(getAdminAccountId).mockResolvedValue(null)
  expect((await GET(new Request(url))).status).toBe(401)
  expect((await analyze(post({}))).status).toBe(401)
  expect(readImage).not.toHaveBeenCalled()
  expect(writeNote).not.toHaveBeenCalled()
})

it('renders model strings as editable text and rejects untrusted node types or malformed results', () => {
  expect(parseAnalysis(JSON.stringify(a))).toEqual(a)
  expect(parseAnalysis(JSON.stringify({ ...a, points: [42] }))).toBeNull()
  expect(parseAnalysis('not json')).toBeNull()
  expect(isDraft({ ...blank(), body: { type: 'doc', content: blocks(a, 'ABCD') } })).toBe(true)
  expect(isDraft({ ...blank(), body: { type: 'doc', content: [{ type: 'image', attrs: { src: 'https://example.org' } }] } })).toBe(false)
})

it('does not silently overwrite an older revision', async () => {
  expect((await POST(post({ revision: 7 }))).status).toBe(409)
  expect(writeNote).toHaveBeenCalledWith(3, id, 7, blank())
})

it('builds a vision request from a saved private screenshot and uses the selected style', async () => {
  const png = await sharp({ create: { width: 8, height: 8, channels: 3, background: 'white' } }).png().toBuffer()
  vi.mocked(readImage).mockResolvedValue('data:image/png;base64,' + png.toString('base64'))
  const fetcher = vi.fn(async (_url: string, _init: RequestInit) =>
    Response.json({ choices: [{ message: { content: JSON.stringify(a) } }] }))
  vi.stubGlobal('fetch', fetcher)
  expect((await analyze(post({ style: 'invalid' }))).status).toBe(400)
  expect(fetcher).not.toHaveBeenCalled()
  expect(await (await analyze(post({}))).json()).toEqual({...a,folder:'待定'})
  expect(readImage).toHaveBeenCalledWith(3, id, imageId)
  const sent = JSON.parse(String(fetcher.mock.calls[0][1].body))
  expect(sent.model).toBe('deepseek-v4.1-flash')
  expect(sent.messages[0].content).toContain('初学者')
  expect(sent.messages[1].content[1].image_url.url).toMatch(/^data:image\/png;base64,/)
})
