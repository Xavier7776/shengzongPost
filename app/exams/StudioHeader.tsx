export function StudioHeader({ builder }: { builder: boolean }) {
  return <header className="ms-head">
    <div>
      <span className="ms-over">{builder ? 'QUIZ BUILDER' : 'ESSAY REVIEW'}</span>
      <h1>{builder ? '自定义题库生成器' : 'AI 论文诊断室'}</h1>
      <p>{builder ? '把 Excel 里的单选题变成一组可直接试做、判分和查看解析的练习。' : '写清楚了项目背景，却漏了你的决策？用一段软考高项草稿，检查从问题到结果的逻辑。'}</p>
    </div>
    <svg aria-hidden="true" viewBox="0 0 184 126" fill="none" stroke="currentColor" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round">
      <g transform="rotate(10 90 60)"><rect x="60" y="12" width="88" height="102" rx="10" fill="#ffdc91"/></g>
      <g transform="rotate(-8 80 60)"><rect x="36" y="10" width="90" height="103" rx="9" fill="white"/>
        <path d="M50 25h31" strokeWidth="6"/>
        {builder ? <><path d="M49 38h63v58H49zM49 57h63M49 76h63M70 38v58M91 38v58"/><path d="M54 48l4 4 7-9M75 66l4 4 7-9M96 85l4 4 7-9"/></>
          : <><path d="M50 42h61M50 55h47M50 68h56M50 81h30M50 94h39"/><path stroke="#e39b31" strokeWidth="5" d="M50 58h30"/></>}</g>
      <circle cx="130" cy="83" r="26" fill="currentColor"/>
      {builder ? <path d="M123 72v22l18-11z" fill="white" stroke="white"/> : <path d="M118 83l8 8 16-16" stroke="white" strokeWidth="5"/>}
      <path d="M19 27v16m-8-8h16M162 11v10m-5-5h10"/>
    </svg>
  </header>
}
