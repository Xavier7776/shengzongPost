import { createHash } from 'node:crypto'
import { sql } from './_core'
import { plain } from '@/features/notes/organize'
import { diagnose, recommend, type Digest, type Topic, type Attempt, type Overview } from '@/features/notes/insights'
import { cardKey } from './note-learning'
import { edges, preferences, todayLog } from './note-workspace'
import type { Quiz, Saved } from '@/features/notes/model'

const limit=10
function excerpt(body:Saved['body']) {
  const text=plain(body).trim()
  return text.length>1400?text.slice(0,700)+'\n…\n'+text.slice(-700):text
}

export async function insights(owner:number) {
  const now=Date.now()
  const [rows,history,links,settings,log,reviews,cache] = await Promise.all([
    sql`SELECT n.id,n.title,n.folder,n.quiz,n.revision,p.revision AS finished,
      CASE WHEN n.id IN (SELECT id FROM study_live_notes WHERE user_id=${owner}
        ORDER BY updated_at DESC,id LIMIT ${limit}) THEN n.body END AS body
      FROM study_live_notes n LEFT JOIN study_path_progress p ON p.user_id=n.user_id AND p.note_id=n.id
      WHERE n.user_id=${owner} ORDER BY n.updated_at DESC,n.id`,
    sql`SELECT note_id AS id,card_key AS key,rating,reviewed_at AS at FROM study_review_log
      WHERE user_id=${owner} AND reviewed_at>now()-interval '30 days' ORDER BY reviewed_at DESC LIMIT 2000`,
    edges(owner),preferences(owner),todayLog(owner,now),
    sql`SELECT r.note_id,r.card_key,r.attempts,floor(extract(epoch FROM r.due_at)*1000) AS due
      FROM study_note_reviews r JOIN study_live_notes n ON n.user_id=r.user_id AND n.id=r.note_id
      WHERE r.user_id=${owner} AND jsonb_array_length(n.quiz)>0`,
    sql`SELECT fingerprint,content,generated_at FROM study_insights WHERE user_id=${owner}`
  ])
  const questions=new Map<string,string>()
  const notes:Topic[]=rows.map(row=>{
    for(const q of row.quiz as Quiz[]) questions.set(row.id+cardKey(q),q.question)
    return {id:row.id,title:row.title||'未命名笔记',folder:row.folder,revision:row.revision,quizzes:row.quiz.length,practice:row.quiz[0]?.question,
      done:row.finished===row.revision,text:row.body ? excerpt(row.body) : ''}
  })
  // Count today's queue using the unique cards already read for the summary.
  // As in schedule(), retries bypass the goal and reviewed cards precede new ones.
  const progress=new Map(reviews.map(r=>[String(r.note_id)+r.card_key,r]))
  let retries=0,reviewedDue=0,fresh=0
  for(const key of questions.keys()) {
    const row=progress.get(key)
    if(row && Number(row.due)>now)continue
    if(log.seen.has(key))retries++
    else if(row?.attempts)reviewedDue++
    else fresh++
  }
  const slots=Math.max(0,settings.goal-log.seen.size)
  const due=retries+Math.min(slots,reviewedDue+Math.min(fresh,Math.max(0,settings.newLimit-log.introduced)))
  const attempts:Attempt[]=history.flatMap(a=>{
    const question=questions.get(a.id+a.key)
    return question?[{id:a.id,key:a.key,question,rating:a.rating,at:new Date(a.at).getTime()}]:[]
  })
  const {weak,reviewed}=diagnose(notes,attempts)
  const ranked=recommend(notes,weak,links,settings.focus)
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
    focus:!!n.folder && n.folder===settings.focus,weak:weak.filter(w=>w.id===n.id).slice(0,2).map(w=>w.question),
    related:selected.flatMap((b,j)=>links.some(e=>(e.a===n.id && e.b===b.id)||(e.b===n.id && e.a===b.id))?[j+1]:[])}))
  const fingerprint=createHash('sha256').update(JSON.stringify([input,selected.map(n=>[n.id,n.revision]),
    ranked.map(n=>[n.id,n.revision,n.reason,n.task])])).digest('hex')
  const saved=cache[0]?.fingerprint===fingerprint?cache[0]:null
  const digest:Digest=saved?.content ?? {points:selected.slice(0,3).map(n=>{
    const quote=(n.text.includes('今日模拟答辩题目') && n.practice && n.text.includes(n.practice.split('\n')[0])
      ? n.practice.split('\n')[0].slice(0,120) : undefined) ?? n.text.split('\n').find(line=>line.trim().length>=10 && !line.includes('AI 提炼'))?.slice(0,120) ?? n.text.slice(0,100)
    return {id:n.id,title:n.title,point:quote,quote}
  }),path:ranked}
  const overview:Overview={...digest,path:digest.path.map(n=>({...n,done:!!byId.get(n.id)?.done})),
    weak:weak.slice(0,5),reviewed,due,goal:settings.goal,completed:log.seen.size,
    generated:saved?.generated_at??null,covered:selected.length}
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
