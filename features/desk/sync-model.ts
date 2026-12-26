import { isRecord, validId } from '../questions/model'
import { isPlanDate } from '../study-plan/model'

export type Daily = { day:string; count:number; correct:number }
export type Grade = Daily & { id:string }
export type SyncData = Daily & { links:Record<string,string> }
export type Batch = { grades:Grade[]; links:Record<string,string> }

export function validGrade(value:unknown):value is Grade {
  if(!isRecord(value) || !isPlanDate(value.day) || typeof value.id!=='string')return false
  const {id,day,count,correct}=value
  const legacy=id.endsWith(':'+day) && validId(id.slice(0,-11))
  return typeof count==='number' && Number.isInteger(count) && count>0 && count<=2147483647 &&
    typeof correct==='number' && Number.isInteger(correct) && correct>=0 && correct<=count &&
    (legacy || (validId(id) && count===1))
}
export function validBatch(value:unknown):value is Batch {
  return isRecord(value) && Array.isArray(value.grades) && value.grades.length<=200 && value.grades.every(validGrade)
    && isRecord(value.links) && Object.keys(value.links).length<=200
    && Object.entries(value.links).every(([q,n])=>validId(q)&&validId(n))
}
