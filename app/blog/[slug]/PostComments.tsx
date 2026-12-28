import { ServerView } from '@/lib/ServerView'
// app/blog/[slug]/PostComments.tsx
import type { Post, PostMeta } from '@/lib/db/posts'
import CommentSection from '@/components/sections/CommentSection'
import PostActions from '@/components/sections/PostActions'
import ViewTracker from '@/components/sections/ViewTracker'
import ShareButtons from '@/components/sections/ShareButtons'
import PostNavigation from '@/components/sections/PostNavigation'
import RelatedContent from '@/components/sections/RelatedContent'
import { Suspense } from 'react'

interface PostCommentsProps {
  post: Post
  prev: PostMeta | null
  next: PostMeta | null
}

export default function PostComments({ post, prev, next }: PostCommentsProps) {
  const { slug } = post

  return <ServerView view="ui.discussion" state={null} slots={{
    tracker: <ViewTracker slug={slug} />,
    actions: <PostActions slug={slug} />,
    share: <ShareButtons title={post.title} slug={slug} />,
    navigation: <PostNavigation prev={prev} next={next} />,
    related: <Suspense fallback={null}><RelatedContent slug={slug} /></Suspense>,
    comments: <CommentSection slug={slug} />,
  }} />
}
