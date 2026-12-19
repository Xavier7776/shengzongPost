import { describe, expect, it, vi, beforeEach } from 'vitest'
import { NextRequest } from 'next/server'
import { parseDraft, parseBackup } from '@/features/questions/model'
import { getAdminAccountId } from '@/lib/auth'
import { questionImage, questionImages, saveQuestion, markQuestion, updateMistakes } from '@/lib/db/private-questions'
import { GET, POST } from '@/app/api/admin/questions/route'

vi.mock('@/lib/auth', () => ({ getAdminAccountId: vi.fn() }))
vi.mock('@/lib/db/private-questions', () => ({
  questionImage: vi.fn(), questionImages: vi.fn(), saveQuestion: vi.fn(), markQuestion: vi.fn(), deleteQuestion: vi.fn(), updateMistakes: vi.fn(),
}))

const id = 'cc95ee05-a851-40db-901c-4869c85e07ef'
const url = 'https://example.test/api/admin/questions?id=' + id + '&revision=1'
const item = { q: '示例', a: '答案', project: '笔记', c: '网络', fav: true }
const post = (data: object, origin = 'https://example.test') => POST(new NextRequest(url, {
  method: 'POST', headers: { origin }, body: JSON.stringify({ owner: 7, id, revision: 0, type: 'save', item, ...data }),
}))

beforeEach(() => {
  vi.clearAllMocks()
  vi.mocked(getAdminAccountId).mockResolvedValue(7)
})

describe('private question bank', () => {
  it('reads the offline backup and retains project and archive state in v2', () => {
    const [old] = parseBackup({ version: 1, items: [{ q: ' Q ', a: 'A', c: '', fav: true }] })
    expect(old).toEqual({ q: 'Q', a: 'A', c: '未分类', project: '', archived: false, mistakes: 0, fav: true, images: { q: [], a: [] } })
    expect(parseBackup({ version: 2, items: [{ ...item, archived: true, mistakes: 3 }] })[0]).toMatchObject({ ...item, archived: true, mistakes: 3 })
    for (const mistakes of [-2, 1.5, 2147483648, '1']) expect(parseDraft({ ...item, mistakes })).toBeNull()
    expect(() => parseBackup({ items: [item, { q: 'blank', a: ' ' }] })).toThrow('第 2 题')
  })

  it('rejects remote images, invalid payloads, excessive count and invalid fields', async () => {
    for (const image of ['https://example.test/a.jpg', 'data:image/svg+xml;base64,QQ==', 'data:image/png;base64,QQ==']) {
      expect((await post({ item: { ...item, images: { q: [image], a: [] } } })).status).toBe(400)
    }
    expect(parseDraft({ ...item, images: { q: Array(9).fill('data:image/png;base64,Xg=='), a: [] } })).toBeNull()
    expect(parseDraft({ ...item, project: 'a'.repeat(81) })).toBeNull()
    expect(saveQuestion).not.toHaveBeenCalled()
  })

  it('requires an active admin, same origin and unchanged account', async () => {
    expect((await post({}, 'https://elsewhere.invalid')).status).toBe(403)
    expect((await post({ owner: 9 })).status).toBe(401)
    vi.mocked(getAdminAccountId).mockResolvedValue(null)
    expect((await post({})).status).toBe(401)
    expect((await GET(new Request(url))).status).toBe(401)
    expect(questionImages).not.toHaveBeenCalled()
    expect(saveQuestion).not.toHaveBeenCalled()
  })

  it('only records or clears mistakes for the current admin and revision', async () => {
    expect((await post({ type: 'mistake' })).status).toBe(400)
    expect((await post({ type: 'mistake', owner: 9, revision: 1 })).status).toBe(401)
    expect(updateMistakes).not.toHaveBeenCalled()
    vi.mocked(updateMistakes).mockResolvedValueOnce(2)
    expect(await (await post({ type: 'mistake', revision: 1 })).json()).toEqual({ revision: 2 })
    expect(updateMistakes).toHaveBeenCalledWith(7, id, 1, false)
    expect((await post({ type: 'mastered', revision: 1 })).status).toBe(409)
    expect(updateMistakes).toHaveBeenCalledWith(7, id, 1, true)
  })

  it('checks owner and revision when loading a private image', async () => {
    vi.mocked(questionImages).mockResolvedValueOnce(null)
    vi.mocked(questionImage).mockResolvedValueOnce('data:image/png;base64,YQ==')
    expect((await GET(new Request(url + '&side=a&index=-1'))).status).toBe(400)
    expect(questionImage).not.toHaveBeenCalled()
    expect((await GET(new Request(url))).status).toBe(404)
    expect(questionImages).toHaveBeenCalledWith(7, id, 1)
    const response = await GET(new Request(url + '&side=q&index=0'))
    expect(questionImage).toHaveBeenCalledWith(7, id, 1, 'q', 0)
    expect(questionImages).toHaveBeenCalledTimes(1)
    expect(response.headers.get('cache-control')).toBe('private, no-store')
    expect(response.headers.get('content-type')).toBe('image/png')
    expect(await response.text()).toBe('a')
  })

  it('rejects stale changes and only modifies flags on the signed-in owner’s row', async () => {
    vi.mocked(saveQuestion).mockResolvedValueOnce(1)
    expect((await post({})).status).toBe(200)
    expect(saveQuestion).toHaveBeenCalledWith(7, id, 0, expect.objectContaining(item))
    expect((await post({ type: 'mark', revision: 3, archived: true, fav: false })).status).toBe(409)
    expect(markQuestion).toHaveBeenCalledWith(7, id, 3, false, true)
  })
})
