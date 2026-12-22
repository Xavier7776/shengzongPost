import { Bold, Code2, Heading2, Italic, List, ListOrdered, Quote, Redo2, Undo2, Upload } from 'lucide-react'
import { type Editor, useEditorState } from '@tiptap/react'
import s from './notes.module.css'

export function EditorTools({ editor, pick }: { editor: Editor; pick: () => void }) {
  const active = useEditorState({ editor, selector: ({ editor: e }) => ({
    bold: e.isActive('bold'), italic: e.isActive('italic'), heading: e.isActive('heading'),
    ordered: e.isActive('orderedList'), quote: e.isActive('blockquote'), list: e.isActive('bulletList'), code: e.isActive('codeBlock'), undo: e.can().undo(), redo: e.can().redo(),
  }) })
  const focus = () => editor.chain().focus()
  return <div className={s.tools} role="group" aria-label="文本格式">
    <button title="加粗" aria-pressed={active.bold} onClick={() => focus().toggleBold().run()}><Bold /></button>
    <button title="斜体" aria-pressed={active.italic} onClick={() => focus().toggleItalic().run()}><Italic /></button>
    <button title="小标题" aria-pressed={active.heading} onClick={() => focus().toggleHeading({ level: 2 }).run()}><Heading2 /></button>
    <span />
    <button title="项目列表" aria-pressed={active.list} onClick={() => focus().toggleBulletList().run()}><List /></button>
    <button title="编号列表" aria-pressed={active.ordered} onClick={() => focus().toggleOrderedList().run()}><ListOrdered /></button>
    <span />
    <button title="引用" aria-pressed={active.quote} onClick={() => focus().toggleBlockquote().run()}><Quote /></button>
    <button title="代码块" aria-pressed={active.code} onClick={() => focus().toggleCodeBlock().run()}><Code2 /></button>
    <span />
    <button title="撤销" disabled={!active.undo} onClick={() => focus().undo().run()}><Undo2 /></button>
    <button title="重做" disabled={!active.redo} onClick={() => focus().redo().run()}><Redo2 /></button>
    <button className={s.upload} aria-label="上传截图" title="上传截图" onClick={pick}><Upload /><b>上传截图</b></button>
  </div>
}
