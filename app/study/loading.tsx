export default function StudyLoading() {
  return (
    <main role="status" className="min-h-dvh bg-[#f6f8fb] text-slate-600">
      <div className="flex h-14 items-center border-b bg-white px-[4vw] font-semibold sm:h-16">正在打开知屿…</div>
      <div aria-hidden className="mx-auto max-w-[908px] px-3 pt-4 sm:px-6 sm:pt-12">
        <div className="space-y-6 rounded-2xl border bg-white p-6 motion-safe:animate-pulse">
          <div className="h-6 w-32 rounded bg-slate-200" />
          <div className="h-12 rounded-lg bg-slate-100" />
          <div className="h-12 rounded-lg bg-slate-100" />
        </div>
      </div>
    </main>
  )
}
