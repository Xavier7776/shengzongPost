import { marked, type Token } from 'marked'
import type { JSONContent as Node } from '@tiptap/core'
import { isDraft, type Draft } from '@/features/notes/model'
import { tagsOf, validTags, type ImportFile } from '@/features/notes/collection-model'

type Document=Draft & {tags:string[]}
const paragraph=(content:Node[]):Node=>({type:'paragraph',content})
const text=(value:string,marks:NonNullable<Node['marks']>=[]):Node=>({type:'text',text:value,...(marks.length?{marks}:{})})

function inline(tokens:Token[],marks:NonNullable<Node['marks']>=[]):Node[] {
  return tokens.flatMap((t):Node[]=>{
    if(t.type==='br') return [{type:'hardBreak'}]
    if(t.type==='codespan') return [text(t.text,[{type:'code'}])]
    const style=t.type==='strong'?'bold':t.type==='em'?'italic':t.type==='del'?'strike':''
    const children='tokens' in t?t.tokens:null
    if(style && children) return inline(children,[...marks,{type:style}])
    // URLs and raw markup stay inert in the editor. Never fetch embedded images.
    if(t.type==='image' || t.type==='link' || t.type==='html') return [text(t.raw,marks)]
    if(children) return inline(children,marks)
    const raw='text' in t?t.text:t.raw
    return raw?[text(raw,marks)]:[]
  })
}
function blocks(tokens:Token[]):Node[] {
  return tokens.flatMap((t):Node[]=>{
    switch(t.type) {
      case 'space':return []
      case 'code':return [{type:'codeBlock',attrs:{language:t.lang?.split(/\s/)[0].slice(0,60)||null},content:t.text?[text(t.text)]:[]}]
      case 'hr':return [{type:'horizontalRule'}]
      case 'heading':return [{type:'heading',attrs:{level:2},content:inline(t.tokens??[])}]
      case 'blockquote':return [{type:'blockquote',content:blocks(t.tokens??[])}]
      case 'list':return [{type:t.ordered?'orderedList':'bulletList',...(t.ordered?{attrs:{start:Number(t.start)||1}}:{}),
        content:t.items.map((item:{tokens:Token[]})=>{
          const content=blocks(item.tokens)
          if(content[0]?.type!=='paragraph') content.unshift(paragraph([]))
          return {type:'listItem',content}
        })}]
      default:return [paragraph(inline([t]))]
    }
  })
}

function decoded(s:string) {
  try {return JSON.parse(s)} catch {return s.replace(/^['"]|['"]$/g,'')}
}
export function readMarkdown(file:ImportFile):Document {
  let source=file.text.replace(/^\uFEFF/,'').replace(/\r\n?/g,'\n').trim()
  if(!source || source.includes('\0')) throw new Error('文件为空或编码无效')
  const meta=new Map<string,unknown>()
  const head=/^---\n([\s\S]*?)\n---(?:\n|$)/.exec(source)
  if(head && /^(title|folder|tags|quiz):/m.test(head[1])) {
    source=source.slice(head[0].length).trim()
    let collecting=false
    for(const line of head[1].split('\n')) {
      const pair=/^(title|folder|tags|quiz):\s*(.*)$/.exec(line)
      if(collecting && /^\s*-\s+/.test(line)) {
        (meta.get('tags') as unknown[]).push(decoded(line.replace(/^\s*-\s+/,'')))
        continue
      }
      collecting=pair?.[1]==='tags' && !pair[2]
      if(pair) meta.set(pair[1],collecting?[]:decoded(pair[2]))
    }
  }
  const tokens=marked.lexer(source)
  const first=tokens[0]
  const h1=first?.type==='heading' && first.depth===1?first.text:''
  if(h1) tokens.shift()
  const labels=meta.get('tags')??[]
  const tags=tagsOf((Array.isArray(labels)?labels:String(labels).replace(/^\[|\]$/g,'').split(/[,，]/)).map(t=>String(t).trim().replace(/^['"]|['"]$/g,'')))
  const content=blocks(tokens)
  const draft={title:String(meta.get('title')??(h1||file.name.replace(/\.(md|markdown)$/i,''))),
    folder:String(meta.get('folder')??''),tags,quiz:meta.get('quiz')??[],
    body:{type:'doc',content:content.length?content:[paragraph([])]}}
  if(!isDraft(draft) || !validTags(tags) || JSON.stringify(draft).length>600000) throw new Error('标题、目录、标签或正文超出限制')
  return draft
}
function render(node:Node):string {
  const kids=node.content??[]
  const body=kids.map(render)
  const value=body.join('')
  switch(node.type) {
    case 'text': {
      const raw=node.text??''
      if(node.marks?.some(m=>m.type==='code')) {
        const tick=String.fromCharCode(96).repeat(1+Math.max(0,...Array.from(raw.matchAll(/\x60+/g),m=>m[0].length)))
        return tick+' '+raw+' '+tick
      }
      let s=raw.replace(/([\\*\x60_[\]<>~])/g,'\\$1').replace(/^(\s*)([#>+-]|\d+\.)(?=\s)/gm,'$1\\$2')
      for(const mark of node.marks??[]) {
        const delimiter=mark.type==='bold'?'**':mark.type==='italic'?'*':mark.type==='strike'?'~~':''
        s=delimiter+s+delimiter
      }
      return s
    }
    case 'codeBlock':{
      const code=kids.map(n=>n.text).join('')
      const fence=String.fromCharCode(96).repeat(1+Math.max(2,...Array.from(code.matchAll(/\x60+/g),m=>m[0].length)))
      return fence+(node.attrs?.language||'')+'\n'+code+'\n'+fence
    }
    case 'heading':return '## '+value
    case 'horizontalRule':return '---'
    case 'hardBreak':return '  \n'
    case 'blockquote':return body.join('\n\n').replace(/^/gm,'> ')
    case 'orderedList':case 'bulletList':return body.map((part,i)=>{
      const bullet=node.type==='orderedList'?((node.attrs?.start??1)+i)+'. ':'- '
      return bullet+part.replace(/\n/g,'\n'+' '.repeat(bullet.length))
    }).join('\n')
    case 'doc':case 'listItem':return body.join('\n\n')
    default:return value
  }
}
export function writeMarkdown(note:Document) {
  const json=JSON.stringify
  return ['---','title: '+json(note.title),'folder: '+json(note.folder),'tags: '+json(note.tags),
    ...(note.quiz.length?['quiz: '+json(note.quiz)]:[]),'---','',...(note.title?['# '+note.title.replace(/[\r\n]/g,' '),'']:[]),render(note.body),''].join('\n')
}
