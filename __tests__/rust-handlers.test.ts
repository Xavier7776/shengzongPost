// @vitest-environment node
/// <reference types="vite/client" />
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { NextRequest } from 'next/server'

// Run the exported route, write guard, compiled Rust and the real operation
// bindings. Only I/O is mocked, including the identity supplied by NextAuth.
const { session, admin, calls } = vi.hoisted(() => ({
  session: vi.fn(), admin: vi.fn(),
  calls: Object.fromEntries([
      'createComment', 'getApprovedComments', 'toggleCommentLike', 'updateCommentStatus', 'deleteComment',
      'getEditRequestsByUser', 'getEditRequestById',
      'chargeResearch', 'createCursorEffect', 'createFrame', 'createHeroSlide', 'createProject',
      'createResearchReport', 'deleteCursorEffect', 'deleteFrame', 'deleteGalleryImage', 'deleteHeroSlide',
      'deleteProject', 'deleteResearchReport', 'equipCursorEffect', 'equipFrame', 'getAllCommentsAdmin',
      'getAllCursorEffects', 'getAllCursorEffectsAdmin', 'getAllEditRequests', 'getAllFrames',
      'getAllFramesAdmin', 'getAllGalleryImages', 'getAllHeroSlides', 'getAllPosts', 'getAllProjectsAdmin',
      'getAllUsers', 'getEnabledHeroSlides', 'getEnabledProjects', 'getFollowCounts', 'getFollowStatus',
      'getFollowers', 'getFollowing', 'getGrowthRanking', 'getNotifications', 'getPointHistory',
      'getPoints', 'getPostReactions', 'getPostsByAuthor', 'getPostsPaginated', 'getResearchReportById',
      'getResearchReports', 'getSkillBySlug', 'getSkillCategories', 'getSkills', 'getTopPages',
      'getTopReferrers', 'getTrending', 'getTrendingLanguages', 'getUnreadNotificationCount',
      'getUserBookmarks', 'getUserCursorEffects', 'getUserEquippedCursorEffect', 'getUserEquippedFrame',
      'getUserFrames', 'getUserLikedPosts', 'getVisitorDailyTrend', 'getVisitorStats',
      'incrementViewCount', 'isBookmarked', 'likeGalleryImage', 'markAllNotificationsAsRead',
      'markNotificationAsRead', 'purchaseCursorEffect', 'purchaseFrame', 'rewardPostRead',
      'subscribeNewsletter', 'toggleBookmark', 'toggleFollow', 'toggleReaction', 'updateCursorEffect',
      'updateFrame', 'updateGalleryImage', 'updateHeroSlide', 'updateProject',
  ].map(name => [name, vi.fn()])),
}))
vi.mock('next-auth', () => ({ getServerSession: session }))
vi.mock('@/lib/authOptions', () => ({ authOptions: {} }))
vi.mock('@/lib/auth', () => ({ requireAdminApi: admin }))
vi.mock('@/lib/db', () => calls)
vi.mock('@/lib/db-skills', () => calls)
vi.mock('@/lib/db-trending', () => calls)
vi.mock('@/lib/content-cache', () => ({ invalidatePublishedContent: () => 'invalidated' }))
vi.mock('@/lib/github-assets', () => ({ deleteGitHubAsset: vi.fn() }))
vi.mock('@/lib/auth-rate-limit', () => ({ allowAuthAttempt: async () => true }))
vi.mock('@/lib/rate-limit', () => ({ clientIp: () => 'unknown' }))

type Route = (req: NextRequest, ctx: { params: Promise<Record<string, string>> }) => Promise<Response>
const endpoints = import.meta.glob<Record<string, Route>>('../app/api/**/route.ts')
const requestId = '00000000-0000-4000-8000-000000000001'
async function request(path: string, method = 'GET', body?: unknown) {
  const file = path.split('?')[0]
  const handler = (await endpoints['../app/api/' + file + '/route.ts']())[method]
  const req = new NextRequest('https://test.example/api/' + path, {
    method, headers: { origin: 'https://test.example', 'content-type': 'application/json' },
    body: JSON.stringify(body),
  })
  return handler(req, { params: Promise.resolve({ id: '9', slug: 'example' }) })
}
beforeEach(() => {
  session.mockReset().mockResolvedValue({ user: { id: '7' } })
  admin.mockReset().mockResolvedValue({ user: { id: '7', role: 'admin' } })
  for (const fn of Object.values(calls)) fn.mockReset().mockResolvedValue({ id: 9 })
  calls.getPoints.mockResolvedValue(200)
  calls.getSkills.mockResolvedValue({ skills: [], total: 52 })
  calls.getTrending.mockResolvedValue({ trending: [], crawledAt: null })
  calls.chargeResearch.mockResolvedValue({ paid: true, remaining: 10, refSlug: 'reference' })
  calls.deleteGalleryImage.mockResolvedValue('gallery/key')
  calls.deleteProject.mockResolvedValue(null)
})

const product = { key: 'k', name: '测试', css_key: 'test', price: 5, rarity: 'rare', render_type: 'gif' }
const routes: [string, string, string, unknown?][] = [
  ['GET', 'notifications', 'getNotifications'],
  ['GET', 'notifications/unread-count', 'getUnreadNotificationCount'],
  ['POST', 'notifications/read-all', 'markAllNotificationsAsRead'],
  ['POST', 'notifications', 'markNotificationAsRead', { notification_id: requestId }],
  ['GET', 'shop/frames', 'getAllFrames'],
  ['GET', 'shop/cursors', 'getAllCursorEffects'],
  ['POST', 'shop/frames/purchase', 'purchaseFrame', { frameId: 1 }],
  ['POST', 'shop/cursors/purchase', 'purchaseCursorEffect', { effectId: 2 }],
  ['POST', 'shop/frames/equip', 'equipFrame', { frameId: null }],
  ['POST', 'shop/cursors/equip', 'equipCursorEffect', { effectId: null }],
  ['GET', 'admin/shop/frames', 'getAllFramesAdmin'],
  ['POST', 'admin/shop/frames', 'createFrame', product],
  ['GET', 'admin/shop/cursors', 'getAllCursorEffectsAdmin'],
  ['POST', 'admin/shop/cursors', 'createCursorEffect', product],
  ['PATCH', 'admin/shop/frames/[id]', 'updateFrame', { enabled: false }],
  ['PATCH', 'admin/shop/cursors/[id]', 'updateCursorEffect', { enabled: false }],
  ['DELETE', 'admin/shop/frames/[id]', 'deleteFrame'],
  ['DELETE', 'admin/shop/cursors/[id]', 'deleteCursorEffect'],
  ['GET', 'research/reports', 'getResearchReports'],
  ['GET', 'research/reports/[id]', 'getResearchReportById'],
  ['DELETE', 'research/reports/[id]', 'deleteResearchReport'],
  ['POST', 'research/reports', 'createResearchReport', { topic: '报告' }],
  ['GET', 'research/points', 'getPoints'],
  ['POST', 'research/points', 'chargeResearch', { requestId }],
  ['GET', 'points', 'getPointHistory'],
  ['GET', 'comments/all', 'getAllCommentsAdmin'],
  ['GET', 'edit-requests/all', 'getAllEditRequests'],
  ['GET', 'analytics/stats', 'getVisitorStats'],
  ['GET', 'admin/users', 'getAllUsers'],
  ['GET', 'skills?includeCategories=1', 'getSkillCategories'],
  ['GET', 'skills/[slug]', 'getSkillBySlug'],
  ['GET', 'trending', 'getTrending'],
  ['GET', 'user/posts?userId=8', 'getPostsByAuthor'],
  ['GET', 'user/liked-posts?userId=8', 'getUserLikedPosts'],
  ['GET', 'posts/public', 'getAllPosts'],
  ['POST', 'posts/view', 'incrementViewCount', { slug: 'post' }],
  ['GET', 'bookmarks', 'getUserBookmarks'],
  ['POST', 'bookmarks', 'toggleBookmark', { slug: 'post' }],
  ['GET', 'reactions?slug=post', 'getPostReactions'],
  ['POST', 'reactions', 'toggleReaction', { slug: 'post', type: 'like' }],
  ['GET', 'follows?targetId=8', 'getFollowStatus'],
  ['POST', 'follows', 'toggleFollow', { targetId: 8 }],
  ['POST', 'newsletter', 'subscribeNewsletter', { email: 'example@test.invalid' }],
  ['GET', 'gallery', 'getAllGalleryImages'],
  ['POST', 'gallery/[id]/like', 'likeGalleryImage'],
  ['PATCH', 'gallery/[id]', 'updateGalleryImage', { title: 'test' }],
  ['DELETE', 'gallery/[id]', 'deleteGalleryImage'],
  ['GET', 'projects', 'getEnabledProjects'],
  ['POST', 'projects', 'createProject', { slug: 'demo', name: 'Demo' }],
  ['PATCH', 'projects/[id]', 'updateProject', { name: 'Changed' }],
  ['DELETE', 'projects/[id]', 'deleteProject'],
  ['GET', 'slides', 'getEnabledHeroSlides'],
  ['POST', 'slides', 'createHeroSlide', { img: '/test.png', title: 'Slide', subtitle: 'test' }],
  ['PATCH', 'slides/[id]', 'updateHeroSlide', { title: 'test' }],
  ['DELETE', 'slides/[id]', 'deleteHeroSlide'],
]

describe('Rust HTTP adapters', () => {
  it.each(routes)('%s %s uses the bound operation', async (method, path, fn, body) => {
    const response = await request(path, method, body)
    expect(response.status).toBe(200)
    expect(calls[fn]).toHaveBeenCalledTimes(1)
  })
  it('never chooses a private account from request data', async () => {
    await request('notifications?page=3&pageSize=25&userId=11')
    expect(calls.getNotifications).toHaveBeenCalledWith(7, 25, 50)
    await request('research/reports', 'POST', { user_id: 11, topic: '标题', report_content: '正文' })
    expect(calls.createResearchReport).toHaveBeenCalledWith(expect.objectContaining({ user_id: 7, topic: '标题' }))
    await request('shop/frames/purchase', 'POST', { userId: 11, frameId: 9 })
    expect(calls.purchaseFrame).toHaveBeenCalledWith(7, 9)
    const balance = await request('points?userId=11')
    expect(await balance.json()).toEqual({ points: 200 })
    expect(calls.getPointHistory).not.toHaveBeenCalled()
    expect(balance.headers.get('cache-control')).toBe('no-store')
  })
  it('rejects administrative lists and does not fall back to a public list', async () => {
    admin.mockResolvedValue(null)
    for (const path of ['projects?admin=1', 'slides?admin=1', 'admin/shop/frames', 'analytics/stats', 'admin/users']) {
      expect((await request(path)).status).toBe(401)
    }
    for (const effect of Object.values(calls)) expect(effect).not.toHaveBeenCalled()
  })
  it('never loads personal data for anonymous catalogs', async () => {
    session.mockResolvedValue(null)
    calls.getAllFrames.mockResolvedValue([])
    const result = await request('shop/frames')
    expect(await result.json()).toEqual({ frames: [], purchased: [], points: 0, equippedFrameId: null })
    expect(calls.getUserFrames).not.toHaveBeenCalled()
    expect(calls.getPoints).not.toHaveBeenCalled()
  })
  it('reads reactions only after a committed change', async () => {
    const order: string[] = []
    calls.toggleReaction.mockImplementation(async () => { await Promise.resolve(); order.push('write') })
    calls.getPostReactions.mockImplementation(async () => { order.push('read'); return { likes: 7 } })
    const result = await request('reactions', 'POST', { slug: 'demo', type: 'like' })
    expect(order).toEqual(['write', 'read'])
    expect(await result.json()).toEqual({ likes: 7 })
  })
  it('rejects invalid projects before touching the database', async () => {
    const res = await request('projects', 'POST', { slug: 'abc', name: 'x', demo_url: 'javascript:invalid' })
    expect(res.status).toBe(400)
    expect(calls.createProject).not.toHaveBeenCalled()
  })
  it('keeps the API envelope and public cache only for trending', async () => {
    calls.getGrowthRanking.mockResolvedValue([{ crawled_at: 'today' }])
    calls.getTrendingLanguages.mockResolvedValue(['Rust'])
    const result = await request('trending?period=growth')
    expect(result.headers.get('cache-control')).toContain('s-maxage=300')
    expect(await result.json()).toMatchObject({ total: 1, crawledAt: 'today', languages: ['Rust'] })
    expect((await request('trending?period=other')).status).toBe(400)
  })
})

describe('discussion and review endpoints', () => {
  it('keeps anonymous comments readable, with no anonymous mutations', async () => {
    session.mockResolvedValue(null)
    calls.getApprovedComments.mockResolvedValue([{ id: 2 }])
    expect(await (await request('comments?slug=example')).json()).toEqual([{ id: 2 }])
    expect(calls.getApprovedComments).toHaveBeenCalledWith('example', null)
    expect((await request('comments', 'PATCH', { commentId: 2 })).status).toBe(401)
    expect(calls.toggleCommentLike).not.toHaveBeenCalled()
  })
  it('ignores author and moderation fields supplied by the commenter', async () => {
    session.mockResolvedValue({ user: { id: '7', name: 'Reader' } })
    const response = await request('comments', 'POST', {
      post_slug: 'example', content: '  reply  ', parent_id: '5', user_id: 1, user_name: 'other', status: 'approved',
    })
    expect(await response.json()).toMatchObject({ pending: true })
    expect(calls.createComment).toHaveBeenCalledWith({
      post_slug: 'example', content: 'reply', parent_id: 5, user_id: 7, user_name: 'Reader',
    })
    await request('comments', 'PATCH', { commentId: 2, user_id: 3 })
    expect(calls.toggleCommentLike).toHaveBeenCalledWith(2, 7)
  })
  it('maps moderation decisions and requires administrator permission for deletion', async () => {
    await request('comments/[id]', 'PATCH', { action: 'reject' })
    expect(calls.updateCommentStatus).toHaveBeenCalledWith(9, 'rejected')
    calls.updateCommentStatus.mockRejectedValueOnce(new Error('Comment not found'))
    expect((await request('comments/[id]', 'PATCH', { action: 'approve' })).status).toBe(404)
    admin.mockResolvedValueOnce(null)
    expect((await request('comments/[id]', 'DELETE')).status).toBe(401)
    expect(calls.deleteComment).not.toHaveBeenCalled()
    expect(await (await request('comments/[id]', 'DELETE')).json()).toEqual({ ok: true })
    expect(calls.deleteComment).toHaveBeenCalledWith(9)
  })
  it('checks the owner before returning an individual submission', async () => {
    calls.getEditRequestById.mockResolvedValue({ user_id: 1 })
    expect((await request('edit-requests/my/[id]')).status).toBe(403)
    expect((await request('edit-requests/all/[id]')).status).toBe(200)
    await request('edit-requests')
    expect(calls.getEditRequestsByUser).toHaveBeenCalledWith(7)
  })
})
