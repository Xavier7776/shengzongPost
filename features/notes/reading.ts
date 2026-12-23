import type { JSONContent } from '@tiptap/core'
import { plain } from './organize'
import { validId } from '@/features/questions/model'

export function illustration(line:string) {
  const ref = /^!\[([^\]\n]*)\]\(attachment:([^)]+)\)$/.exec(line.trim())
  return ref && validId(ref[2]) ? {id:ref[2], caption:ref[1]} : null
}

// Keep original blocks intact, including headings embedded inside a single answer.
export function readingSections(body:JSONContent) {
  const nodes=body.content ?? []
  const heading=(i:number)=>nodes[i]?.type==='heading' ? plain(nodes[i]).trim() : ''
  const first=nodes.findIndex((_,i)=>heading(i).includes('今日模拟答辩题目'))
  const split=nodes.findIndex((_,i)=>heading(i).includes('详细参考答案'))
  const last=nodes.findLastIndex((_,i)=>/^问题\s*\d+/.test(heading(i)))
  const end=nodes.findIndex((_,i)=>i>last && /^(?:[三四五六]、|当日复习|本期核心|核心公式|重点记忆|知识点自测|本期自测)/.test(heading(i)))
  const stop=end<0 ? nodes.length : end
  function groups(from:number,to:number) {
    const starts=nodes.flatMap((_,i)=>i>from && i<to && /^问题\s*\d+/.test(heading(i)) ? [i] : [])
    return starts.map((i,k)=>({
      title:heading(i), number:Number(heading(i).match(/\d+/)?.[0]),
      nodes:nodes.slice(i+1,starts[k+1]??to), index:i,
    }))
  }
  if(first<0 || split<=first)return null
  const questions=groups(first,split), answers=groups(split,stop)
  if(!questions.length || questions.length!==answers.length ||
    questions.some((q,i)=>q.number!==i+1 || answers[i].number!==q.number))return null
  return {
    preface:nodes.slice(0,first), questions, answers,
    questionIntro:nodes.slice(first+1,questions[0].index),
    answerIntro:nodes.slice(split+1,answers[0].index), review:nodes.slice(stop),
    questionTitle:heading(first), answerTitle:heading(split),
  }
}

export function answerInfo(nodes:JSONContent[]) {
  const text=nodes[0] && plain(nodes[0])
  const header=text && /^\*\*(?:正式答辩|开题答辩)?第\s*\d+\s*期\s*·[^·]+·\s*(.+?)\*\*\s*·?\s*(.*)$/.exec(text)
  return header ? {topic:header[1],reference:header[2],body:nodes.slice(1)} : {topic:'',reference:'',body:nodes}
}

export function readingBlocks(nodes:JSONContent[]) {
  const blocks:({text:string}|{figure:NonNullable<ReturnType<typeof illustration>>}|{node:JSONContent})[]=[]
  let lines:string[]=[]
  function flush() {
    // Keep TeX lines starting with '=' or '-' out of Markdown's block syntax.
    const text=lines.join('\n').trim().replace(/\\\[[\s\S]*?\\\]/g,m=>m.replace(/\r?\n/g,' '))
    if(text) blocks.push({text})
    lines=[]
  }
  for(const node of nodes) {
    const value=plain(node)
    const figure=node.type==='paragraph' && illustration(value)
    if(figure) {flush();blocks.push({figure});continue}
    if(node.type==='paragraph' && !node.content?.some(c=>c.marks?.length)) {
      const table=/^\s*\|.*\|\s*\n\s*\|[ :|\-]+\|/m.test(value)
      if(table)flush()
      lines.push(node.content?.map(c=>c.type==='hardBreak'?'\n':c.text).join('')??'')
      if(table)flush()
    } else {
      flush()
      blocks.push({node})
    }
  }
  flush()
  return blocks
}
