// app/blog/page.tsx
import { getPostsPaginated, getPostsPaginatedByTag, getBlogTagCounts, getPopularPosts } from '@/lib/db'
import type { Metadata } from 'next'
import { unstable_cache } from 'next/cache'
import BlogList from './BlogList'

export const revalidate = 60

export const metadata: Metadata = {
  title: '技术随笔 — MindStack.',
  description: '关于前端架构、设计系统与工程实践的思考',
}

const PAGE_SIZE = 12

function loadList(page: number, tag: string | null) {
  return Promise.all([
    tag ? getPostsPaginatedByTag(page, PAGE_SIZE, tag) : getPostsPaginated(page, PAGE_SIZE),
    getBlogTagCounts(),
    getPopularPosts(8),
  ])
}

// searchParams makes the page dynamic. Share just the public navigation target,
// without generating cache keys for arbitrary user-supplied filters.
const firstPage = unstable_cache(() => loadList(1, null),
  ['blog-index-v1', String(PAGE_SIZE)], { revalidate: 60, tags: ['published-content'] })

export default async function BlogPage({ searchParams }: { searchParams: Promise<{ page?: string; tag?: string }> }) {
  const { page: pageParam, tag: tagParam } = await searchParams
  const page = Math.max(1, parseInt(pageParam ?? '1', 10) || 1)
  // Tag filters are executed in Neon across all published posts, not only current page.
  const tag = tagParam?.trim() && tagParam.length <= 100 ? tagParam.trim() : null
  const [result, tagCounts, popularPosts] = await (page === 1 && !tag ? firstPage() : loadList(page, tag))
  return <BlogList
    posts={result.posts} total={result.total} page={page} pageSize={PAGE_SIZE}
    globalTags={tagCounts} popularPostsData={popularPosts} selectedTag={tag}
  />
}
