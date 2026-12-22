import Workspace from '@/features/notes/NotesWorkspace'

export const metadata = { title: { absolute:'知屿 · 学习笔记' }, robots:{ index:false,follow:false } }
export default function NotesPage() {
  return <Workspace startHome/>
}
