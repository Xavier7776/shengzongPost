import { useMemo, type ReactNode } from 'react'
import type { Question } from './model'
import Pictures from './Pictures'
import QuestionText from './QuestionText'
import s from './bank.module.css'

export default function AnswerBody({ item, zoom, highlight }: {
  item: Question; zoom: (url: string) => void; highlight?: (value: string) => ReactNode
}) {
  // An attachment reference is local to the current answer and never an external URL.
  const blocks = useMemo(() => {
    const remaining = new Set(Array.from({ length: item.aCount }, (_, i) => i))
    const parts: (string | number)[] = []
    let start = 0
    for (const match of item.a.matchAll(/^!\[图 \d+\]\(attachment:(\d+)\)\s*$/gm)) {
      const index = Number(match[1]) - 1
      if (!remaining.delete(index)) continue
      parts.push(item.a.slice(start, match.index).trim(), index)
      start = match.index + match[0].length
    }
    parts.push(item.a.slice(start).trim(), ...remaining)
    return parts
  }, [item.a, item.aCount])
  return <div className={s.body}>
    {blocks.map((block, i) => typeof block === 'number'
      ? <Pictures key={i} item={item} side="a" zoom={zoom} index={block} />
      : block && <QuestionText key={i} text={block} highlight={highlight} />)}
  </div>
}
