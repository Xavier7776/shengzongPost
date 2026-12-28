// app/admin/page.tsx
import { ServerView } from '@/lib/ServerView'
import { Plus, MessageCircle, Images, Layers, ClipboardCheck, ShoppingBag, FolderKanban, BarChart3, BookOpen, NotebookPen } from 'lucide-react'
import { requireAdmin } from '@/lib/auth'
import { getAllPostsAdmin, getPendingCommentsCount, getPendingEditRequestsCount } from '@/lib/db'
import AdminPostList from '@/components/admin/AdminPostList'

export default async function AdminPage() {
  await requireAdmin()
  const [posts, pendingComments, pendingEdits] = await Promise.all([
    getAllPostsAdmin(),
    getPendingCommentsCount(),
    getPendingEditRequestsCount(),
  ])

  return <ServerView view="ui.admin"
    state={{ count: posts.length, edits: Number(pendingEdits), comments: Number(pendingComments) }}
    slots={{
      reviews: <ClipboardCheck className="w-4 h-4" />,
      comments: <MessageCircle className="w-4 h-4" />,
      layers: <Layers className="w-4 h-4" />,
      shop: <ShoppingBag className="w-4 h-4" />,
      projects: <FolderKanban className="w-4 h-4" />,
      images: <Images className="w-4 h-4" />,
      learn: <BookOpen className="w-4 h-4" />,
      study: <NotebookPen className="w-4 h-4" aria-hidden="true" />,
      charts: <BarChart3 className="w-4 h-4" />,
      new: <Plus className="w-4 h-4" />,
      posts: <AdminPostList posts={posts} />,
    }} />
}
