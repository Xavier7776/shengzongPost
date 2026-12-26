// @vitest-environment node
import { readFileSync } from 'node:fs'
import { PGlite } from '@electric-sql/pglite'
import { afterAll, beforeAll, expect, it, vi } from 'vitest'
import { practiceHistory, linkedQuestions, linkQuestion, readStudySync, syncBatch } from '@/lib/db/desk-sync'
import { saveQuestion } from '@/lib/db/private-questions'
import { parseDraft } from '@/features/questions/model'

const db=new PGlite()
vi.mock('@/lib/db/_core',()=>({sql:async(strings:TemplateStringsArray,...args:unknown[])=>{
  const query=strings.reduce((s,p,i)=>s+(i?'$'+i:'')+p,'')
  return (await db.query(query,args)).rows
}}))
const first='10000000-0000-4000-8000-000000000001'
const second='10000000-0000-4000-8000-000000000002'
const foreign='10000000-0000-4000-8000-000000000003'
const q='20000000-0000-4000-8000-000000000001'
const day='2026-12-26'
const item=parseDraft({q:'问题',a:'答案',c:'分类'})!
beforeAll(async()=>{
  await db.exec('CREATE TABLE users(id integer PRIMARY KEY); INSERT INTO users VALUES(1),(2);')
  for(const file of ['062_private_questions','063_question_mistakes','064_study_notes']){
    await db.exec(readFileSync('supabase/migrations/'+file+'.sql','utf8'))
  }
  await db.exec(`ALTER TABLE study_notes ADD COLUMN deleted_at timestamptz;
    CREATE VIEW study_live_notes AS SELECT * FROM study_notes WHERE deleted_at IS NULL;
    INSERT INTO study_notes(user_id,id,title,folder,body,quiz)
    SELECT owner,id::uuid,'笔记','','{"type":"doc"}','[]' FROM (VALUES
      (1,'${first}'),(1,'${second}'),(2,'${foreign}')) AS x(owner,id)`)
  const sql=readFileSync('supabase/migrations/071_study_sync.sql','utf8')
  await db.exec(sql)
  await db.exec(sql)
},30000)
afterAll(()=>db.close())

it('adds a question and its link atomically, checks both owners, and does not revive stale links',async()=>{
  expect(await saveQuestion(1,q,0,item,foreign)).toBeUndefined()
  expect(await saveQuestion(1,q,0,item,first)).toBe(1)
  expect((await readStudySync(1,day)).links).toEqual({[q]:first})
  expect(await linkedQuestions(1,[q])).toMatchObject([{id:q,q:'问题'}])
  expect(await linkedQuestions(2,[q])).toEqual([])
  expect(await linkQuestion(1,q,foreign,first)).toBe(false)
  expect(await linkQuestion(2,q,foreign,null)).toBe(false)
  expect(await linkQuestion(1,q,second,first)).toBe(true)
  expect(await linkQuestion(1,q,null,first)).toBe(false)
  await syncBatch(1,{grades:[],links:{[q]:first}})
  expect((await readStudySync(1,day)).links).toEqual({[q]:second})
  await db.query('UPDATE study_notes SET deleted_at=now() WHERE id=$1',[second])
  expect((await readStudySync(1,day)).links).toEqual({})
  expect(await linkQuestion(1,q,first,null)).toBe(true)
  expect(await linkQuestion(1,q,null,first)).toBe(true)
  await syncBatch(1,{grades:[],links:{[q]:second}})
  await syncBatch(1,{grades:[],links:{[q]:first}})
  expect((await readStudySync(1,day)).links).toEqual({})
})

it('adds independent device totals exactly once per event and separates accounts and days',async()=>{
  const yesterday='2026-12-25'
  const legacy={id:first+':'+day,day,count:5,correct:3}
  const a={id:first,day,count:1,correct:1}
  const b={id:second,day,count:1,correct:0}
  await syncBatch(1,{grades:[a,legacy,{id:foreign,day:yesterday,count:1,correct:0}],links:{}})
  await syncBatch(1,{grades:[a,b,legacy],links:{}})
  await syncBatch(2,{grades:[b],links:{}})
  expect(await readStudySync(1,day)).toMatchObject({count:7,correct:4})
  expect(await readStudySync(1,yesterday)).toMatchObject({count:1,correct:0})
  expect(await practiceHistory(1)).toEqual([{day,count:7,correct:4},{day:yesterday,count:1,correct:0}])
  expect(await practiceHistory(2)).toEqual([{day,count:1,correct:0}])
  expect(await readStudySync(2,day)).toMatchObject({count:1,correct:0})
})
