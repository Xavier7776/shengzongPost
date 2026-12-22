import { isRecord } from '@/features/questions/model'
import { textOK } from './model'
import type { Grade, Reference } from './learning'
import type { Edge } from './workspace'

export type Topic = { id:string; revision:number; title:string; folder:string; text:string; done:boolean; quizzes:number; practice?:string }
export type Attempt = { id:string; question:string; key:string; rating:Grade; at:number }
export type Weakness = { id:string; title:string; question:string; struggles:number; total:number; last:Grade; score:number }
export type Step = Pick<Topic,'id'|'revision'|'title'|'done'> & { task:string; reason:string }
export type Point = Reference & { point:string }
export type Digest = { points:Point[]; path:Step[] }
export type Overview = Digest & { generated:string|null; weak:Weakness[]; reviewed:number; due:number; completed:number; goal:number; covered:number }

export function diagnose(topics:Topic[], attempts:Attempt[]) {
  const byId = new Map(topics.map(n=>[n.id,n]))
  const byQuestion = new Map<string,Attempt[]>()
  for (const a of attempts) {
    if (!byId.has(a.id)) continue
    const key = a.id+a.key
    const group = byQuestion.get(key) ?? []
    group.push(a)
    byQuestion.set(key,group)
  }
  const weak:Weakness[] = []
  for (const group of byQuestion.values()) {
    const recent = group.sort((a,b)=>b.at-a.at).slice(0,5)
    const {id,question,rating:last} = recent[0]
    const struggles = recent.filter(a=>a.rating!=='good').length
    if (last==='good' && (struggles<2 || recent[1]?.rating==='good')) continue
    const score = recent.reduce((sum,a,i)=>sum+(a.rating==='again'?2:a.rating==='hard'?1:0)/(i+1),0)
    weak.push({id,title:byId.get(id)!.title,question,last,score,struggles,total:recent.length})
  }
  return { weak:weak.sort((a,b)=>b.score-a.score), reviewed:byQuestion.size }
}

export function recommend(notes:Topic[],weak:Weakness[],edges:Edge[],focus:string) {
  const problems=new Map<string,Weakness>()
  for(const w of weak) if(!problems.has(w.id)) problems.set(w.id,w)
  const problem = (id:string)=>problems.get(id)
  const used = new Set<string>()
  const path:Step[]=[]
  for (let step=0;step<Math.min(6,notes.length);step++) {
    const previous=path.at(-1)
    const adjacent=new Set(edges.flatMap(e=>e.a===previous?.id?[e.b]:e.b===previous?.id?[e.a]:[]))
    const related=(id:string)=>adjacent.has(id)
    const priority=(n:Topic)=>(problem(n.id)?.score??0)*5 + (related(n.id)?3:0) +
      (focus && focus===n.folder?2:0) + (n.quizzes?0.5:0)
    const n=notes.filter(t=>!used.has(t.id)).sort((a,b)=>priority(b)-priority(a))[0]
    const difficult=problem(n.id)
    used.add(n.id)
    path.push({id:n.id,title:n.title,revision:n.revision,done:n.done,
      reason:difficult?'优先巩固薄弱题':related(n.id)?'与上一步双向关联':focus && focus===n.folder?'重点目录':'近期笔记',
      task:difficult?'尝试独立作答 · '+difficult.question:n.practice?'先独立回答 · '+n.practice:'复述主要结论，写下一个具体例子。'})
  }
  return path
}

export function parseDigest(value:unknown,notes:Topic[],path:Step[]):Digest|null {
  if (!isRecord(value) || !Array.isArray(value.points) || !Array.isArray(value.path)) return null
  const points:Point[]=[]
  for (const p of value.points) {
    if (!isRecord(p) || typeof p.index!=='number' || !textOK(p.quote,240) || !textOK(p.point,300)) continue
    const n=notes[p.index-1]
    if (!n || !p.point.trim() || p.quote.trim().length<2 || !n.text.includes(p.quote.trim())) continue
    if (points.length<5 && !points.some(x=>x.point===p.point)) points.push({ id:n.id,title:n.title,quote:p.quote.trim(),point:p.point })
  }
  if (!points.length) return null
  const steps:Step[]=[]
  for (const item of value.path) {
    if (!isRecord(item) || typeof item.index!=='number' || !textOK(item.task,200) || !item.task.trim() ||
        !textOK(item.reason,100) || !item.reason.trim()) continue
    const n=notes[item.index-1]
    if (!n || steps.some(s=>s.id===n.id)) continue
    steps.push({id:n.id,title:n.title,done:n.done,revision:n.revision,task:item.task,reason:item.reason})
  }
  return {points,path:[...steps,...path.filter(n=>!steps.some(s=>s.id===n.id))].slice(0,6)}
}
