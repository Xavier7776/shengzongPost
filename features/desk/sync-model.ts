import { web } from '@/shared/rust/web'

export type Daily = { day:string; count:number; correct:number }
export type Grade = Daily & { id:string }
export type SyncData = Daily & { links:Record<string,string> }
export type Batch = { grades:Grade[]; links:Record<string,string> }

export function validGrade(value:unknown):value is Grade {
  return web<boolean>('desk.grade', value)
}

export function validBatch(value:unknown):value is Batch {
  return web<boolean>('desk.batch', value)
}
