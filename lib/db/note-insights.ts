import { createHash } from 'node:crypto'
import { sql } from './_core'
import { plain } from '@/features/notes/organize'
import { diagnose, recommend, type Digest, type Topic, type Attempt, type Overview } from '@/features/notes/insights'
import { cardKey } from './note-learning'
import { defaults } from '@/features/notes/workspace'
import { readSnapshot, recentCount as limit, type Snapshot } from './note-snapshot'
import type { Quiz, Saved } from '@/features/notes/model'

function excerpt(body:Saved['body']) {
  const text=plain(body).trim()
  return text.length>1400?text.slice(0,700)+'\n…\n'+text.slice(-700):text
}

export async function insights(owner:number, preloaded?:Snapshot) {
  const now=Date.now()
  const snapshot=preloaded??await readSnapshot(owner,null,'insights')
  if(!snapshot?.study || snapshot.owner!==owner)throw new Error('Missing study snapshot')
  const rows=snapshot.notes??[]
  const {history,links,settings,today,reviews,cache}=snapshot.study
  const log={seen:new Set(today?.map(r=>r.id+r.key)),introduced:today?.filter(r=>r.fresh).length??0}
  const preferences=settings??defaults
  const relations=links??[]
  const questions=new Map<string,string>()
  const notes:Topic[]=rows.map(row=>{
    for(const q of row.quiz as Quiz[]) questions.set(row.id+cardKey(q),q.question)
    return {id:row.id,title:row.title||'未命名笔记',folder:row.folder,revision:row.revision,quizzes:row.quiz.length,practice:row.quiz[0]?.question,
      done:row.finished===row.revision,text:row.body ? excerpt(row.body) : ''}
  })
  // Count today's queue using the unique cards already read for the summary.
  // As in schedule(), retries bypass the goal and reviewed cards precede new ones.
  const progress=new Map(reviews?.map(r=>[r.id+r.key,r]))
  let retries=0,reviewedDue=0,fresh=0
  for(const key of questions.keys()) {
    const row=progress.get(key)
    if(row && Number(row.due)>now)continue
    if(log.seen.has(key))retries++
    else if(row?.attempts)reviewedDue++
    else fresh++
  }
  const slots=Math.max(0,preferences.goal-log.seen.size)
  const due=retries+Math.min(slots,reviewedDue+Math.min(fresh,Math.max(0,preferences.newLimit-log.introduced)))
  const attempts:Attempt[]=(history??[]).flatMap(a=>{
    const question=questions.get(a.id+a.key)
    return question?[{id:a.id,key:a.key,question,rating:a.rating,at:new Date(a.at).getTime()}]:[]
  })
  const {weak,reviewed}=diagnose(notes,attempts)
  const ranked=recommend(notes,weak,relations,preferences.focus)
  const order=new Set([...ranked.map(n=>n.id),...notes.map(n=>n.id)])
  const byId=new Map(notes.map(n=>[n.id,n]))
  // Recent bodies usually suffice. Fetch older recommendations or replacements
  // for empty notes in batches, without mixing new text with an old revision.
  const recent=new Set(notes.slice(0,limit).map(n=>n.id))
  const candidates=Array.from(order,id=>byId.get(id)!).filter(n=>n.text || !recent.has(n.id))
  const selected:Topic[]=[]
  for(let i=0;i<candidates.length && selected.length<limit;i+=limit) {
    const batch=candidates.slice(i,i+limit)
    const missing=batch.filter(n=>!recent.has(n.id)).map(n=>n.id)
    if(missing.length) {
      const extra=await sql`SELECT id,body,revision FROM study_live_notes WHERE user_id=${owner}
        AND id IN (SELECT value::uuid FROM jsonb_array_elements_text(${JSON.stringify(missing)}::jsonb))`
      for(const row of extra) {
        const note=byId.get(row.id)
        if(note && note.revision===row.revision) note.text=excerpt(row.body)
      }
    }
    selected.push(...batch.filter(n=>n.text).slice(0,limit-selected.length))
  }
  const input=selected.map((n,i)=>({index:i+1,title:n.title,folder:n.folder,body:n.text,
    focus:!!n.folder && n.folder===preferences.focus,weak:weak.filter(w=>w.id===n.id).slice(0,2).map(w=>w.question),
    related:selected.flatMap((b,j)=>relations.some(e=>(e.a===n.id && e.b===b.id)||(e.b===n.id && e.a===b.id))?[j+1]:[])}))
  const fingerprint=createHash('sha256').update(JSON.stringify([input,selected.map(n=>[n.id,n.revision]),
    ranked.map(n=>[n.id,n.revision,n.reason,n.task])])).digest('hex')
  const saved=cache?.fingerprint===fingerprint?cache:null
  const digest:Digest=saved?.content ?? {points:selected.slice(0,3).map(n=>{
    const quote=(n.text.includes('今日模拟答辩题目') && n.practice && n.text.includes(n.practice.split('\n')[0])
      ? n.practice.split('\n')[0].slice(0,120) : undefined) ?? n.text.split('\n').find(line=>line.trim().length>=10 && !line.includes('AI 提炼'))?.slice(0,120) ?? n.text.slice(0,100)
    return {id:n.id,title:n.title,point:quote,quote}
  }),path:ranked}
  const overview:Overview={...digest,path:digest.path.map(n=>({...n,done:!!byId.get(n.id)?.done})),
    weak:weak.slice(0,5),reviewed,due,goal:preferences.goal,completed:log.seen.size,
    generated:saved?.generated_at?new Date(saved.generated_at).toISOString():null,covered:selected.length}
  return {overview,input,selected,fingerprint}
}

export async function saveDigest(owner:number,fingerprint:string,content:Digest) {
  await sql`INSERT INTO study_insights (user_id,fingerprint,content) VALUES (${owner},${fingerprint},${JSON.stringify(content)}::jsonb)
    ON CONFLICT(user_id) DO UPDATE SET fingerprint=EXCLUDED.fingerprint,content=EXCLUDED.content,generated_at=now()`
}

export async function markStep(owner:number,id:string,revision:number,done:boolean) {
  if(!done) {
    await sql`DELETE FROM study_path_progress WHERE user_id=${owner} AND note_id=${id} AND revision=${revision}`
    return true
  }
  const [row]=await sql`INSERT INTO study_path_progress(user_id,note_id,revision)
    SELECT user_id,id,revision FROM study_live_notes WHERE user_id=${owner} AND id=${id} AND revision=${revision}
    ON CONFLICT(user_id,note_id) DO UPDATE SET revision=EXCLUDED.revision RETURNING revision`
  return !!row
}
