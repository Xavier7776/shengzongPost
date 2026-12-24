import { useEffect, type ReactNode } from 'react'
import { EditorContent, useEditor, type Editor } from '@tiptap/react'
import StarterKit from '@tiptap/starter-kit'
import Placeholder from '@tiptap/extension-placeholder'
import { CodeBlock } from './CodeBlock'
import { EditorTools } from './EditorTools'
import type { Saved } from './model'
import s from './notes.module.css'

const extensions = [StarterKit.configure({ link: false, codeBlock: false, heading: { levels: [2,3] } }),
  CodeBlock,
  Placeholder.configure({ placeholder: '写下你的理解，或粘贴一张学习截图…' })]

export default function NoteEditor({ body, update, ready, pick, children }: {
  body: Saved['body']
  update: (patch: Partial<Saved>) => void
  ready: (editor: Editor) => void
  pick: () => void
  children: ReactNode
}) {
  const editor = useEditor({
    extensions, immediatelyRender: false, content: body,
    editorProps: { attributes: { 'aria-label': '笔记正文', role: 'textbox', 'aria-multiline': 'true' } },
    onUpdate: ({ editor: e }) => update({ body: e.getJSON() }),
  })
  useEffect(() => {
    if (editor) ready(editor)
  }, [editor, ready])
  return <>
    {editor && <EditorTools editor={editor} pick={pick} />}
    {children}
    <EditorContent className={s.body} editor={editor} />
  </>
}
