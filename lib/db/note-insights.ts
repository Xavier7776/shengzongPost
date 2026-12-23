import { createHash } from 'node:crypto'
import { sql } from './_core'
import { plain } from '@/features/notes/organize'
import { diagnose, recommend, type Digest, type Topic, type Attempt, type Overview } from '@/features/notes/insights'
import { cardKey, deck } from './note-learning'
import { edges } from './note-workspace'
import type { Quiz } from '@/features/notes/model'

export async function insights(owner:number) {
  const [rows,history,links,plan,cache] = await Promise.all([
    sql`SELECT n.id,n.title,n.folder,n.body,n.quiz,n.revision,p.revision AS finished
      FROM study_live_notes n LEFT JOIN study_path_progress p ON p.user_id=n.user_id AND p.note_id=n.id
      WHERE n.user_id=${owner} ORDER BY n.updated_at DESC,n.id`,
    sql`SELECT note_id AS id,card_key AS key,rating,reviewed_at AS at FROM study_review_log
      WHERE user_id=${owner} AND reviewed_at>now()-interval '30 days' ORDER BY reviewed_at DESC LIMIT 2000`,
    edges(owner),deck(owner,null),sql`SELECT fingerprint,content,generated_at FROM study_insights WHERE user_id=${owner}`
  ])
  const questions=new Map<string,string>()
  const notes:Topic[]=rows.map(row=>{
    for(const q of row.quiz as Quiz[]) questions.set(row.id+cardKey(q),q.question)
    const text=plain(row.body).trim()
    return {id:row.id,title:row.title||'未命名笔记',folder:row.folder,revision:row.revision,quizzes:row.quiz.length,practice:row.quiz[0]?.question,
      done:row.finished===row.revision,text:text.length>1400?text.slice(0,700)+'\n…\n'+text.slice(-700):text}
  })
  const attempts:Attempt[]=history.flatMap(a=>{
    const question=questions.get(a.id+a.key)
    return question?[{id:a.id,key:a.key,question,rating:a.rating,at:new Date(a.at).getTime()}]:[]
  })
  const {weak,reviewed}=diagnose(notes,attempts)
  const ranked=recommend(notes,weak,links,plan.settings.focus)
  const order=new Set([...ranked.map(n=>n.id),...notes.map(n=>n.id)])
  const byId=new Map(notes.map(n=>[n.id,n]))
  const selected=Array.from(order,id=>byId.get(id)!).filter(n=>n.text).slice(0,10)
  const input=selected.map((n,i)=>({index:i+1,title:n.title,folder:n.folder,body:n.text,
    focus:!!n.folder && n.folder===plan.settings.focus,weak:weak.filter(w=>w.id===n.id).slice(0,2).map(w=>w.question),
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
    weak:weak.slice(0,5),reviewed,due:plan.due,goal:plan.settings.goal,completed:plan.completed,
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
