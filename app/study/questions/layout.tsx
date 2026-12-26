import type { ReactNode } from 'react'

export default function StudyLayout({ children }: { children: ReactNode }) {
  return <div className="relative mx-auto min-h-dvh max-w-6xl px-5 pb-16 pt-24 text-[#252a34] sm:px-6 sm:pb-24 sm:pt-28">
    {children}
  </div>
}
