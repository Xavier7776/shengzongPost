import { useEffect, useRef, useState } from 'react'
import { NodeViewContent, NodeViewWrapper, ReactNodeViewRenderer, type NodeViewProps } from '@tiptap/react'
import CodeBlockLowlight from '@tiptap/extension-code-block-lowlight'
import { common, createLowlight } from 'lowlight'
import { Check, Copy } from 'lucide-react'
import s from './notes.module.css'

function CodeView({ node }: NodeViewProps) {
  const [feedback, setFeedback] = useState('')
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  useEffect(() => () => clearTimeout(timer.current), [])
  async function copy() {
    try {
      await navigator.clipboard.writeText(node.textContent)
      setFeedback('已复制')
    } catch { setFeedback('请手动复制') }
    clearTimeout(timer.current)
    timer.current = setTimeout(() => setFeedback(''), 1800)
  }
  const language = node.attrs.language || '代码'
  return <NodeViewWrapper className={s.code}>
    <div contentEditable={false} className={s.codeTop}>
      {language}
      <button type="button" onMouseDown={e => e.preventDefault()} onClick={copy} title="复制代码" aria-label="复制代码">
        <span role="status">{feedback}</span>{feedback === '已复制' ? <Check /> : <Copy />}
      </button>
    </div>
    <pre><span contentEditable={false} aria-hidden="true" className={s.numbers}>
      {node.textContent.split('\n').map((_, i) => i + 1).join('\n')}
    </span><NodeViewContent<'code'> as="code" /></pre>
  </NodeViewWrapper>
}

export const CodeBlock = CodeBlockLowlight.extend({
  addNodeView() { return ReactNodeViewRenderer(CodeView, { contentDOMElementTag: 'span' }) },
}).configure({ lowlight: createLowlight(common) })
