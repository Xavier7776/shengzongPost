import { memo } from 'react'
import { renderToString } from 'katex'
import 'katex/dist/katex.min.css'
import s from './bank.module.css'

export default memo(function Formula({ text, display }: { text: string; display: boolean }) {
  let html: string
  try {
    html = renderToString(text, { displayMode: display, trust: false, strict: 'ignore',
      maxExpand: 500, maxSize: 20, throwOnError: true })
  } catch {
    return <code>{text}</code>
  }
  // Only KaTeX output, never the original Markdown or arbitrary HTML.
  return <span className={display ? s.displayMath : s.inlineMath} dangerouslySetInnerHTML={{ __html: html }} />
})
