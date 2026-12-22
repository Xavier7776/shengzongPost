import type { JSONContent } from '@tiptap/core'
import { isRecord } from '@/features/questions/model'
import { studyFolder, studyFolders } from './categories'
import { textOK, type Draft, type Quiz } from './model'

export const maxText = 16000
export const maxLines = 300
const roles = ['title','question','answer','heading','paragraph','bullet','code'] as const
type Role = typeof roles[number]
export type Layout = { title:string; folder:string; kinds:Role[] }
type Block = { kind:Role; text:string }

const number = /^(?:第?[一二三四五六七八九十百\d]+题[：:、.．]?|[（(]\d+[)）]|[一二三四五六七八九十百\d]+[、.．)）](?!\d))\s*/
const question = /^(?:问题|提问|问|Q)\s*[\d一二三四五六七八九十]*[：:.、]\s*/i
const answer = /^(?:参考答案|参考回答|答案|回答|答复|答|A)\s*\d*[：:]\s*/i
const bullet = /^[-*•·]\s+/
const heading = /^#{1,6}\s+/
const cleanQuestion = (s:string) => s.replace(heading,'').replace(number,'').replace(question,'').trim() || s

export function sourceLines(source:string) {
  let fenced = false
  const lines:string[] = []
  for (const row of source.replace(/\r\n?/g,'\n').split('\n')) {
    if (/^\s*(?:~~~|\x60{3})/.test(row)) { fenced=!fenced; lines.push(row); continue }
    if (fenced || /^(?:\s{4}|\t)/.test(row)) { if(row.trim()) lines.push(row); continue }
    // Split common inline Q&A boundaries without interpreting decimal values as question numbers.
    const parts = row.trim()
      .split(/(?:\s+|(?<=[？?。！!；;]))(?=(?:参考答案|参考回答|答案|回答|答|问题|问|[QA])\s*\d*[：:]|(?:\d+[、.．)）](?!\d)|第\d+题)\s*[^。？！?]*[？?])/i)
    for (const part of parts) {
      if (!part.trim()) continue
      if (answer.test(part) || /https?:\/\//.test(part)) lines.push(part)
      else lines.push(...part.split(/(?<=？)\s*(?=[^，。！、？\s])|(?<=\?)\s+(?=\S)/))
    }
  }
  return lines
}

function classify(lines:string[], folder='') {
  const source=lines.join('\n')
  return studyFolder({title:'',folder,heading:'',summary:source,points:[],code:source})
}

export function localLayout(lines:string[]):Layout {
  let fenced=false
  const kinds=lines.map((line,i):Role=>{
    if (/^\s*(?:~~~|\x60{3})/.test(line)) {fenced=!fenced; return 'code'}
    if(fenced) return 'code'
    const s=line.trim()
    if(answer.test(s)) return 'answer'
    if(question.test(s.replace(number,'')) || /[？?]$/.test(s)) return 'question'
    if(!i && lines.length>1 && s.length<=60 && (heading.test(s) || /答辩.*(?:问题|汇总|整理|题目|问答|准备|题)$/.test(s))) return 'title'
    if(heading.test(s))return 'heading'
    return bullet.test(s)?'bullet':'paragraph'
  })
  const first=cleanQuestion(lines[0]??'').slice(0,60)
  const title=kinds[0]==='title'?lines[0].trim().replace(heading,''):kinds[0]==='question'?
    (lines.some(s=>s.includes('答辩'))?'论文答辩问题整理':'问题整理'):first
  return {title,folder:classify(lines),kinds}
}

// A model can label the source, but cannot replace, omit or reorder its contents.
export function readLayout(raw:string,lines:string[]):Layout | null {
  try {
    const v:unknown=JSON.parse(raw.trim().replace(/^\x60{3}(?:json)?\s*|\s*\x60{3}$/gi,''))
    if(!isRecord(v) || !textOK(v.title,80) || !v.title.trim() || !textOK(v.folder,60) ||
      !studyFolders.includes(v.folder) || !Array.isArray(v.kinds) || v.kinds.length!==lines.length ||
      !v.kinds.every((r,i)=>roles.includes(r) && (r!=='title' || i===0))) return null
    const fallback=localLayout(lines)
    const kinds:Role[]=v.kinds.map((kind:Role,i)=>{
      const local=fallback.kinds[i]
      if(local==='code' || kind==='code')return 'code'
      if(local==='answer' || local==='question')return local
      return kind
    })
    const first=lines[0].trim().replace(heading,'')
    if(kinds[0]==='title' && (first.length>80 || lines.length===1 || /[？?]$/.test(first))) kinds[0]=fallback.kinds[0]
    return {title:kinds[0]==='title'?first:v.title.trim().replace(/[\r\n]/g,' '),folder:classify(lines,v.folder),kinds}
  } catch {return null}
}

export function questionOffset(body:Draft['body']) {
  let offset=0
  for(const node of body.content??[]) {
    if(node.type!=='heading')continue
    const match=node.content?.[0]?.text?.match(/^(\d{2,6})　/)
    if(match)offset=Number(match[1])
  }
  return offset
}

export function arrange(lines:string[],layout:Layout,offset=0) {
  const blocks:Block[]=[]
  const quiz:Quiz[]=[]
  let count=0
  let active:Quiz | undefined
  let labeled=false
  function finish() {
    if(!active)return
    if(!active.answer && !labeled)blocks.push({kind:'answer',text:''})
    else if(active.answer && active.question.length<=500 && active.answer.length<=1600)quiz.push(active)
    active=undefined
  }
  lines.forEach((line,i)=>{
    const kind=layout.kinds[i]
    const s=line.trim()
    if(kind==='title')return
    if(kind==='question' || kind==='heading')finish()
    if(kind==='question') {
      labeled=false
      active={question:cleanQuestion(s),answer:''}
      blocks.push({kind,text:String(offset + ++count).padStart(2,'0')+'　'+active.question})
    } else if(kind==='code' && blocks.at(-1)?.kind==='code') {
      blocks[blocks.length-1].text+='\n'+line
      if(active)active.answer+='\n'+line
    } else {
      const text=kind==='code'?line:kind==='answer'?s.replace(answer,''):kind==='bullet'?s.replace(bullet,''):s.replace(heading,'')||s
      const firstAnswer=active && !labeled && !active.answer && kind==='paragraph'
      if(kind==='answer' || firstAnswer)labeled=true
      if(active && text)active.answer+=(active.answer?'\n':'')+text
      blocks.push({kind:firstAnswer?'answer':kind,text})
    }
  })
  finish()
  return {blocks,quiz,count}
}

export function formattedDraft(layout:Layout,formatted:ReturnType<typeof arrange>,base:Draft,append:boolean):Draft {
  const existing=base.body.content??[]
  const content:JSONContent[]=existing.length===1 && existing[0].type==='paragraph' && !existing[0].content?.length?[]:[...existing]
  const text=(value:string)=>({type:'text',text:value})
  const title=(value:string)=>({type:'heading',attrs:{level:2},content:[text(value)]})
  if(append && layout.kinds[0]==='title' && base.title && base.title!==layout.title)content.push(title(layout.title))
  for(const block of formatted.blocks) {
    const value=block.text
    if(block.kind==='question' || block.kind==='heading')content.push(title(value))
    else if(block.kind==='code')content.push({type:'codeBlock',content:[text(value)]})
    else if(block.kind==='bullet') {
      const item={type:'listItem',content:[{type:'paragraph',content:[text(value)]}]}
      const last=content.at(-1)
      if(last?.type==='bulletList' && last!==existing.at(-1))last.content?.push(item)
      else content.push({type:'bulletList',content:[item]})
    } else {
      const nodes:JSONContent[]=block.kind==='answer'?[{...text('回答　'),marks:[{type:'bold'}]}]:[]
      if(value)nodes.push(text(value))
      content.push({type:'paragraph',content:nodes})
    }
  }
  const quiz=[...base.quiz]
  for(const pair of formatted.quiz)if(quiz.length<100 && !quiz.some(q=>q.question===pair.question && q.answer===pair.answer))quiz.push(pair)
  return {title:base.title.trim()?base.title:layout.title,folder:append?base.folder:layout.folder,body:{type:'doc',content},quiz}
}
