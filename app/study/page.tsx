import type { Metadata } from 'next'
import DeskStart from '@/features/desk/DeskStart'

export const metadata: Metadata = { title: '知屿 · 学习工作台', robots: { index: false, follow: false } }

// Safe to prefetch in full. No session, query string or private data in the HTML/RSC.
export default function StudyPage() {
  return <DeskStart />
}
