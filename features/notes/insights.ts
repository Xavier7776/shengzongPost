import { server } from '@/lib/rust'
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
  return server<{ weak:Weakness[]; reviewed:number }>('insights.diagnose',{
    topics:topics.map(({id,title})=>({id,title})),attempts,
  })
}

export function recommend(notes:Topic[],weak:Weakness[],edges:Edge[],focus:string) {
  return server<Step[]>('insights.recommend',{
    notes:notes.map(({id,title,revision,folder,quizzes,done,practice})=>({id,title,revision,folder,quizzes,done,practice})),
    weak,edges,focus,
  })
}

export function parseDigest(value:unknown,notes:Topic[],path:Step[]):Digest|null {
  try { return server<Digest|null>('insights.digest',{value,notes,path}) }
  catch { return null }
}
