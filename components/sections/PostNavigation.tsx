import { ServerView } from '@/lib/ServerView'
import { ChevronLeft, ChevronRight } from 'lucide-react'

interface PostMeta {
  slug: string
  title: string
  created_at: string
}

interface PostNavigationProps {
  prev: PostMeta | null
  next: PostMeta | null
}

export default function PostNavigation({ prev, next }: PostNavigationProps) {
  return <ServerView view="ui.adjacent" state={{ prev, next }} slots={{
    left: <ChevronLeft className="w-5 h-5 text-gray-400 group-hover:text-blue-600 group-hover:-translate-x-1 transition-all mt-0.5 flex-shrink-0" />,
    right: <ChevronRight className="w-5 h-5 text-gray-400 group-hover:text-blue-600 group-hover:translate-x-1 transition-all mt-0.5 flex-shrink-0" />,
  }} />
}
