import { server } from '@/lib/rust'

export function isLearnSlug(slug: string) {
  return /^daily-learn-\d{4}-\d{2}-\d{2}$/.test(slug)
}

export function readingStats(content: string, slug: string) {
  return server<{ totalWords: number; minutes: number; practiceMinutes: number | null }>(
    'blog.stats', { content, lesson: isLearnSlug(slug) },
  )
}
