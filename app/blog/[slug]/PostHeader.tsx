import { readingStats } from '@/lib/reading-stats'
// app/blog/[slug]/PostHeader.tsx
import type { Post } from '@/lib/db/posts'
import { ServerView } from '@/lib/ServerView'
import BlogReaderToolbar from './BlogReaderToolbar'
import PostActions from '@/components/sections/PostActions'

interface PostHeaderProps {
  post: Post
  variant?: 'standard' | 'learn'
}

export default function PostHeader({ post, variant = 'standard' }: PostHeaderProps) {
  // Use the same Chinese word boundaries as the original server renderer.
  const segments = new Intl.Segmenter('zh', { granularity: 'word' }).segment(post.title)
  return <ServerView view="ui.header" state={{
    ...readingStats(post.content, post.slug),
    title: post.title, words: Array.from(segments, part => part.segment),
    author: post.author_name, id: post.author_id, created: post.created_at, excerpt: post.excerpt,
  }} slots={{
    actions: <PostActions slug={post.slug} compact />,
    toolbar: <BlogReaderToolbar variant={variant} />,
  }} />
}
