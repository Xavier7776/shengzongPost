import { memo, type ReactNode } from 'react'
import { common, createLowlight } from 'lowlight'

const highlighter = createLowlight(common)
type Nodes = ReturnType<typeof highlighter.highlight>['children']
function render(nodes: Nodes): ReactNode {
  return nodes.map((node, i) => {
    if (node.type === 'text') return node.value
    if (node.type !== 'element') return null
    const names = node.properties.className
    return <span key={i} className={Array.isArray(names) ? names.join(' ') : undefined}>{render(node.children)}</span>
  })
}

export default memo(function Syntax({ language, text }: { language: string; text: string }) {
  if (!highlighter.registered(language) || text.length > 12000) return text
  return render(highlighter.highlight(language, text).children)
})
