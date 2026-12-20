import { Fragment, lazy, memo, Suspense, useMemo, useState, type ReactNode } from 'react'
import { Marked, type Token, type Tokens } from 'marked'
import { Copy, Check } from 'lucide-react'
import { safeLink } from '@/shared/markdown/sanitize'
import s from './bank.module.css'

const Formula = lazy(() => import('./Formula'))
const Syntax = lazy(() => import('./Syntax'))

// Match math before Markdown consumes backslashes, but never inside code tokens.
const markdown = new Marked({ gfm: true, breaks: true, extensions: [{
  name: 'formula', level: 'inline',
  start: src => src.search(/\\(?:\[|\()|\$/),
  tokenizer(src) {
    const match = /^(?:\\\[([\s\S]+?)\\\]|\\\(([\s\S]+?)\\\)|\$\$([\s\S]+?)\$\$|\$(?!\s)((?:\\\$|[^$\n])+?)(?<!\s)\$(?!\d))/.exec(src)
    if (!match) return
    const [, bracket, paren, block, inline] = match
    return { type: 'formula', raw: match[0], text: (bracket ?? paren ?? block ?? inline).trim(),
      display: Boolean(bracket ?? block) }
  },
}] })

function Code({ language, text }: { language: string; text: string }) {
  const [state, setState] = useState('复制代码')
  const plain = !language || /^(text|plain|plaintext)$/i.test(language)
  return <div className={s.codeBlock}>
    <div><span>{language || '文本'}</span><button type="button" onClick={async () => {
      try { await navigator.clipboard.writeText(text); setState('已复制') }
      catch { setState('请手动复制') }
      setTimeout(() => setState('复制代码'), 1800)
    }}>{state === '已复制' ? <Check /> : <Copy />}{state}</button></div>
    <pre tabIndex={0}><code>{plain ? text : <Suspense fallback={text}><Syntax language={language} text={text} /></Suspense>}</code></pre>
  </div>
}

type Highlight = (value: string) => ReactNode
const identity = (value: string) => value

// Only render known elements. Pasted HTML stays literal and external images never auto-load.
function renderTokens(tokens: Token[], highlight: Highlight): ReactNode {
  const nested = (children: Token[] = []) => renderTokens(children, highlight)
  function render(token: Token): ReactNode {
    switch (token.type) {
      case 'space': case 'def': return null
      case 'hr': return <hr />
      case 'br': return <br />
      case 'text': return token.tokens ? nested(token.tokens) : highlight(token.text)
      case 'strong': return <strong>{nested(token.tokens)}</strong>
      case 'del': return <del>{nested(token.tokens)}</del>
      case 'em': return <em>{nested(token.tokens)}</em>
      case 'paragraph': return <p>{nested(token.tokens)}</p>
      case 'heading': {
        const Heading = token.depth < 3 ? 'h3' : 'h4'
        return <Heading>{nested(token.tokens)}</Heading>
      }
      case 'blockquote': return <blockquote>{nested(token.tokens)}</blockquote>
      case 'checkbox': return token.checked ? '☑ ' : '☐ '
      case 'list': {
        const List = token.ordered ? 'ol' : 'ul'
        return <List start={token.start || undefined}>{token.items.map((item: Tokens.ListItem, i: number) =>
          <li key={i}>{nested(item.tokens)}</li>)}</List>
      }
      case 'table': {
        const cells = (row: Tokens.TableCell[]) => row.map((cell, i) => {
          const Cell = cell.header ? 'th' : 'td'
          const compact = cell.text.length <= 16 && /\d+:\d{2}|^第 *\d+ *条$/.test(cell.text)
          return <Cell key={i} data-compact={compact || undefined} scope={cell.header ? 'col' : undefined} style={{ textAlign: cell.align || 'left' }}>{nested(cell.tokens)}</Cell>
        })
        return <div className={s.tableScroll} tabIndex={0}><table>
          <thead><tr>{cells(token.header)}</tr></thead>
          <tbody>{token.rows.map((row: Tokens.TableCell[], i: number) => <tr key={i}>{cells(row)}</tr>)}</tbody>
        </table></div>
      }
      case 'code': return <Code language={token.lang?.split(/\s/)[0] || ''} text={token.text} />
      case 'codespan': return <code>{highlight(token.text)}</code>
      case 'formula': return <Suspense fallback={<code>{token.text}</code>}><Formula text={token.text} display={token.display} /></Suspense>
      case 'link': case 'image': {
        const url = safeLink(token.href)
        const label = token.type === 'image' ? token.text || '图片' : nested(token.tokens)
        return url ? <a href={url} target="_blank" rel="noopener noreferrer">{label}</a> : label
      }
      case 'escape': return highlight(token.text)
      default: return highlight(token.raw)
    }
  }
  return tokens.map((t, i) => <Fragment key={i}>{render(t)}</Fragment>)
}

export default memo(function QuestionText({ text, title, highlight = identity }: {
  text: string; title?: boolean; highlight?: Highlight
}) {
  const tokens = useMemo(() => markdown.lexer(text), [text])
  if (title && tokens.length === 1 && (tokens[0].type === 'paragraph' || tokens[0].type === 'heading')) {
    return <h2 className={s.prose}>{renderTokens(tokens[0].tokens ?? [], highlight)}</h2>
  }
  return <div className={s.prose}>{renderTokens(tokens, highlight)}</div>
})
