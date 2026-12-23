import { Fragment, memo, useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { BookOpenCheck, CalendarDays, ChevronDown, Expand, Images, Layers, ListTree } from 'lucide-react'
import type { JSONContent } from '@tiptap/core'
import QuestionText from '@/features/questions/QuestionText'
import { segments, type Segment } from './demos/catalog'
import { Experiment } from './demos/Experiment'
import { NoteDiagram, diagram } from './NoteDiagram'
import { imageUrl } from './client'
import { plain } from './organize'
import type { Saved } from './model'
import { answerInfo, readingBlocks, readingSections } from './reading'
import s from './reader.module.css'

type Source = {note:Saved; preview:(id:string)=>void}
type Props = Source & {quote?:string; review:()=>void}
const num=(n:number)=>String(n).padStart(2,'0')

function rich(node:JSONContent):ReactNode {
  const children=node.content?.map((c,i)=><Fragment key={i}>{rich(c)}</Fragment>)
  switch(node.type) {
    case 'heading':return <h3>{children}</h3>
    case 'paragraph':return <p>{children}</p>
    case 'blockquote': {
      const data=diagram(node)
      return data?<NoteDiagram data={data}/>:<blockquote>{children}</blockquote>
    }
    case 'bulletList':return <ul>{children}</ul>
    case 'orderedList':return <ol start={node.attrs?.start}>{children}</ol>
    case 'listItem':return <li>{children}</li>
    case 'horizontalRule':return <hr/>
    case 'hardBreak':return <br/>
    case 'codeBlock':return <pre><code>{plain(node)}</code></pre>
    default:return node.marks?.reduce<ReactNode>((text,m)=>{
      switch(m.type) {
        case 'bold':return <strong>{text}</strong>
        case 'italic':return <em>{text}</em>
        case 'strike':return <s>{text}</s>
        case 'underline':return <u>{text}</u>
        case 'code':return <code>{text}</code>
        default:return text
      }
    },node.text)??node.text
  }
}

function Figure({note,preview,id,caption}:Source & {id:string;caption:string}) {
  const [failed,fail]=useState(false)
  const available=note.images.includes(id)
  return <figure className={s.figure}>
    {!available ? <small>原图已移除</small> : <button onClick={()=>preview(id)} aria-label={'查看原图 '+caption}>
      {/* eslint-disable-next-line @next/next/no-img-element -- Same-origin, authenticated original. */}
      {failed ? '加载失败，点击查看原图' : <img src={imageUrl(note.id,id)} alt={caption} loading="lazy" onError={()=>fail(true)}/>}
      <Expand/>
    </button>}
    {caption && <figcaption>{caption}</figcaption>}
  </figure>
}

function Blocks({nodes,...src}:Source & {nodes:JSONContent[]}) {
  return <>{readingBlocks(nodes).map((b,i)=>
    'figure' in b ? <Figure key={b.figure.id+i} {...src} {...b.figure}/> :
    'text' in b ? <QuestionText key={i} text={b.text}/> : <Fragment key={i}>{rich(b.node)}</Fragment>)}</>
}

type Group=NonNullable<ReturnType<typeof readingSections>>['answers'][number]
function Answer({group,parts,...src}:Source & {group:Group;parts:Segment[]}) {
  // Keep the learner's settings when an answer is folded and opened again.
  const [visited,visit]=useState(false)
  const {topic,reference}=answerInfo(group.nodes)
  return <details data-answer="" className={s.answer} onToggle={e=>{visit(e.currentTarget.open||parts.some(p=>!!p.demo))}}>
    <summary><b>{num(group.number)}</b><div>{group.title.replace(/^问题\s*\d+\s*[·：:]?\s*/,'')}
      {topic && <small>{topic}</small>}{reference && <small>{reference}</small>}</div><ChevronDown/></summary>
    {visited && <div className={s.detail}>{parts.map(({demo,nodes},i)=>demo
      ? <Experiment key={i} demo={demo}><Blocks nodes={nodes} {...src}/></Experiment>
      : <Blocks key={i} nodes={nodes} {...src}/>)}</div>}
  </details>
}

function Recall({note,review}:Pick<Props,'note'|'review'>) {
  const [done,check]=useState<number[]>([])
  return <section className={s.recall}>
    <h2><BookOpenCheck/>口述自测 <small>{done.length} / {note.quiz.length}</small></h2>
    {note.quiz.map((q,i)=><div key={i}>
      <input type="checkbox" aria-label={'已回忆第 '+(i+1)+' 题'} checked={done.includes(i)}
        onChange={e=>check(e.target.checked?[...done,i]:done.filter(n=>n!==i))}/>
      <details><summary><QuestionText text={q.question}/><ChevronDown/></summary><QuestionText text={q.answer}/></details>
    </div>)}
    <button onClick={review}>进入复习计划</button>
  </section>
}

export default memo(function NoteReader({note,preview,review,quote}:Props) {
  const src={note,preview}
  const doc=useMemo(()=>readingSections(note.body),[note.body])
  const groups=useMemo(()=>doc?.answers.map(a=>segments(answerInfo(a.nodes).body))??[],[doc])
  const labs=groups.flatMap((parts,index)=>parts.filter(p=>p.demo).map((part,i)=>({title:part.demo!.title,index,i})))
  const root=useRef<HTMLDivElement>(null)
  const [active,select]=useState(0)
  const nodes=note.body.content??[]
  const count=note.images.length+nodes.filter(n=>diagram(n)).length
  const other=doc?doc.review:nodes
  const sections=other.flatMap((n,i)=>n.type==='heading'?[i]:[])
  const refs=useMemo(()=>note.body.content?.map(plain).join('\n')??'',[note.body])
  const rest=note.images.filter(id=>!refs.includes('(attachment:'+id+')'))
  const toc=[
    ...doc?[doc.questionTitle,doc.answerTitle]:[],
    ...sections.map(i=>plain(other[i])),
    ...rest.length?['原始截图']:[],
    ...note.quiz.length?['口述自测']:[],
  ]
  function jumpToExperiment({index,i}:typeof labs[number]) {
    const answer=root.current?.querySelectorAll<HTMLDetailsElement>('details[data-answer]')[index]
    if(!answer)return
    answer.open=true
    function focus() {
      const lab=answer?.querySelectorAll<HTMLElement>('[data-demo]')[i]
      if(!lab)return false
      lab.scrollIntoView({block:'start'})
      lab.focus({preventScroll:true})
      return true
    }
    if(focus())return
    const observer=new MutationObserver(()=>{if(focus())observer.disconnect()})
    observer.observe(answer,{childList:true,subtree:true})
    setTimeout(()=>observer.disconnect(),3000)
  }
  const parts=()=>Array.from(root.current?.querySelectorAll<HTMLElement>('[data-section]')??[])
  function go(i:number) {
    parts()[i]?.scrollIntoView({block:'start'})
    select(i)
  }
  useEffect(()=>{
    const area=root.current?.parentElement
    if(!area)return
    const list=parts()
    function scroll() {
      const top=area!.getBoundingClientRect().top+110
      let index=0
      list.forEach((el,i)=>{if(el.getBoundingClientRect().top<=top)index=i})
      select(index)
    }
    area.addEventListener('scroll',scroll,{passive:true})
    return ()=>area.removeEventListener('scroll',scroll)
  },[doc,note.id])
  useEffect(()=>{
    if(!quote || !root.current)return
    const value=quote.split('\n').sort((a,b)=>b.length-a.length)[0].trim()
    if(!value)return
    const prompt=doc?.questions.some(q=>q.nodes.some(n=>plain(n).includes(value)))
    const index=prompt ? -1 : doc?.answers.findIndex(a=>a.nodes.some(n=>plain(n).includes(value)))??-1
    const answer=root.current.querySelectorAll<HTMLDetailsElement>('details[data-answer]')[index]
    if(answer)answer.open=true
    const area=answer??root.current
    function locate() {
      const hit=Array.from(area.querySelectorAll('p,li,h3,td,pre')).find(n=>n.textContent?.includes(value))
      if(!hit)return false
      hit.scrollIntoView({block:'center'})
      hit.animate([{background:'#d4efde'},{background:'transparent'}],3000)
      return true
    }
    if(locate())return
    answer?.scrollIntoView({block:'start'})
    const observer=new MutationObserver(()=>{if(locate())observer.disconnect()})
    observer.observe(area,{childList:true,subtree:true})
    const timer=setTimeout(()=>observer.disconnect(),3000)
    return ()=>{clearTimeout(timer);observer.disconnect()}
  },[doc,quote])
  const [title,stamp]=note.title.split(/\s+·\s+(?=\d{4}-\d{2}-\d{2}$)/)
  return <div ref={root} className={s.layout} data-reader="">
    <div className={s.article}>
      <h1>{title||'未命名笔记'}</h1>
      <div className={s.meta}>
        {stamp && <div><CalendarDays/>{stamp}</div>}
        {doc && <div><Layers/>{doc.questions.length} 道答辩题</div>}
        {!!count && <div><Images/>{count} 张图</div>}
      </div>
      {!!labs.length && <label className={s.experiments}>
        <select aria-label="直达交互演示" value="" onChange={e=>jumpToExperiment(labs[Number(e.target.value)])}>
          <option value="" disabled>直达交互演示 · 共 {labs.length} 处</option>
          {labs.map((lab,i)=><option key={i} value={i}>第 {lab.index+1} 题 · {lab.title}</option>)}
        </select>
      </label>}
      {toc.length>1 && <label className={s.jump}><ListTree/>本文目录
        <select value={active} onChange={e=>go(Number(e.target.value))}>{toc.map((t,i)=><option key={i} value={i}>{t}</option>)}</select>
      </label>}
      {doc && <>
        {!!doc.preface.length && <div className={s.notice}><Blocks nodes={doc.preface} {...src}/></div>}
        <section data-section="">
          <h2>{doc.questionTitle}</h2>
          <Blocks nodes={doc.questionIntro} {...src}/>
          {doc.questions.map(q=><div key={q.number} className={s.question}>
            <h3><b>{num(q.number)}</b>{q.title.replace(/^问题\s*\d+\s*[·：:]?\s*/,'')}</h3>
            <Blocks nodes={q.nodes.slice(0,1)} {...src}/>
            <Blocks nodes={q.nodes.slice(1)} {...src}/>
          </div>)}
        </section>
        <section data-section="">
          <h2>{doc.answerTitle}</h2>
          <Blocks nodes={doc.answerIntro} {...src}/>
          {doc.answers.map((a,i)=><Answer parts={groups[i]} key={a.number} group={a} {...src}/>)}
        </section>
      </>}
      <Blocks nodes={other.slice(0,sections[0])} {...src}/>
      {sections.map((index,i)=><section data-section="" key={index}>
        <h2>{plain(other[index])}</h2>
        <Blocks nodes={other.slice(index+1,sections[i+1])} {...src}/>
      </section>)}
      {!!rest.length && <section data-section=""><h2>原始截图</h2>{rest.map((id,i)=><Figure key={id} id={id} caption={'图 '+(i+1)} {...src}/>)}</section>}
      {!!note.quiz.length && <div data-section=""><Recall note={note} review={review}/></div>}
    </div>
    {toc.length>1 && <nav aria-label="本文目录" className={s.toc}>
      <h2>本文目录</h2>
      {toc.map((t,i)=><button key={i} aria-current={active===i?'location':undefined} onClick={()=>go(i)}>
        <b>{num(i+1)}</b>{t.replace(/^[一二三四五六]、/,'')}
      </button>)}
    </nav>}
  </div>
})
