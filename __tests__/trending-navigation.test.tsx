import { render, screen } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import SkillsPage from '@/app/skills/page'

const { daily, report } = vi.hoisted(() => ({ daily: vi.fn(), report: vi.fn() }))
vi.mock('next/cache', () => ({ unstable_cache: (fn: () => unknown) => fn }))
vi.mock('@/lib/db-trending', () => ({ getTrending: daily }))
vi.mock('@/lib/security/log', () => ({ logFailure: report }))
vi.mock('@/lib/db-skills', () => ({}))
vi.mock('@/app/skills/TrendingTabs', () => ({ default: () => null }))
vi.mock('@/app/skills/SkillTrendingSwitch', () => ({ default: () => null }))
vi.mock('@/app/skills/SkillList', () => ({ default: () => null }))
vi.mock('@/components/sections/TrendingCard', () => ({
  default: ({ item }: { item: { repo_name: string } }) => <div>{item.repo_name}</div>,
}))
vi.mock('next/dynamic', () => ({ default: () => () => null }))

afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

it('renders the daily ranking in the first render without a second API request', async () => {
  vi.stubGlobal('fetch', vi.fn())
  daily.mockResolvedValueOnce({ trending: [{ repo_name: 'Demo', stars: 10, rank: 1 }], crawledAt: null })
  render(await SkillsPage({ searchParams: Promise.resolve({}) }))
  expect(daily).toHaveBeenCalledWith('daily', 30)
  expect(screen.getByText('Demo')).toBeVisible()
  expect(fetch).not.toHaveBeenCalled()
})

it.each(['daily', 'weekly'])('keeps the client fallback for %s without mixing periods', async period => {
  vi.stubGlobal('fetch', vi.fn(async () => Response.json({
    trending: [{ repo_name: period, stars: 20, rank: 1 }], crawledAt: null,
  })))
  if (period === 'daily') daily.mockRejectedValueOnce(new Error('temporary'))
  render(await SkillsPage({ searchParams: Promise.resolve({ trending_tab: period }) }))
  expect(await screen.findByText(period)).toBeVisible()
  expect(fetch).toHaveBeenCalledWith('/api/trending?period=' + period + '&limit=30', expect.anything())
  expect(daily).toHaveBeenCalledTimes(period === 'daily' ? 1 : 0)
})
