import type { ReactNode } from 'react'

export default function StudyHeader({ title, subtitle, children, embedded }: {
  embedded?: boolean
  title: string
  subtitle: ReactNode
  children: ReactNode
}) {
  if (embedded) return <header className="mb-4 flex flex-wrap items-center justify-between gap-3 border-b border-slate-200 pb-4">
    <p className="text-sm leading-6 text-slate-600">{subtitle}</p>
    <div className="flex flex-wrap items-center gap-1 sm:gap-2">{children}</div>
  </header>
  return <header className="flex flex-wrap items-end justify-between gap-x-2 gap-y-3 border-b border-slate-200 pb-5 sm:gap-x-6 sm:pb-6">
    <div>
      <h1 className="text-[2.25rem] font-bold leading-tight tracking-tight text-[#142034] sm:text-5xl">{title}</h1>
      <p className="mt-2 text-sm leading-6 text-slate-600">{subtitle}</p>
    </div>
    <div className="flex flex-wrap items-center gap-1 sm:gap-2">{children}</div>
  </header>
}
