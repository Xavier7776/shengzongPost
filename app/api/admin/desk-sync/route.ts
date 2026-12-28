import { getAdminAccountId } from '@/lib/auth'
import { withWriteGuard } from '@/lib/security/write-guard'
import { chinaDate } from '@/lib/learn/document'
import { listNightlyReviews } from '@/lib/db/study-nightly'
import { isPlanDate } from '@/features/study-plan/model'
import { practiceAttempts, practiceHistory, linkedQuestions, linkQuestion, readStudySync, syncBatch } from '@/lib/db/desk-sync'
import { isRecord, validId } from '@/features/questions/model'
import { validBatch } from '@/features/desk/sync-model'

const reply=(data:object,status=200)=>Response.json(data,{status,headers:{'Cache-Control':'private, no-store'}})
const invalid=()=>reply({error:'同步数据无效。'},400)
export const POST=withWriteGuard(async request=>{
  const owner=await getAdminAccountId()
  const input:unknown=await request.json()
  if(!owner || !isRecord(input) || input.owner!==owner)return reply({error:'请重新登录当前账号。'},401)
  if(input.type==='history'){
    const query=input.query??''
    if(typeof query!=='string' || query.length>160 || query.includes('\0'))return invalid()
    const [practice,reviews]=await Promise.all([practiceHistory(owner,query),listNightlyReviews(owner,null)])
    return reply({practice,reviews})
  }
  if(input.type==='attempts'){
    if(!isPlanDate(input.day))return invalid()
    return reply({attempts:await practiceAttempts(owner,input.day)})
  }
  if(input.type==='questions'){
    if(!Array.isArray(input.ids) || input.ids.length>50 || !input.ids.every(validId))return invalid()
    const event=input.event
    if(event!==undefined && !validId(event))return invalid()
    return reply({items:await linkedQuestions(owner,input.ids,event)})
  }
  if(input.type==='link'){
    const {question,note,previous}=input
    if(!validId(question) || (note!==null && !validId(note)) || (previous!==null && !validId(previous)))return invalid()
    if(!await linkQuestion(owner,question,note,previous))return reply({error:'关联已变化或内容已删除，请确认最新关联后重试。'},409)
  }else if(input.type==='sync'){
    if(!validBatch(input))return invalid()
    if(input.grades.length || Object.keys(input.links).length)await syncBatch(owner,input)
  }else return invalid()
  return reply(await readStudySync(owner,chinaDate()))
},{maxBytes:64000})
