// @vitest-environment node
import { randomUUID } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { NextRequest } from 'next/server'
import { PGlite } from '@electric-sql/pglite'
import { afterAll, beforeAll, expect, it, vi } from 'vitest'
import { GET, POST } from '@/app/api/admin/notes/learn/route'
import { interval } from '@/features/notes/learning'
import { blank } from '@/features/notes/model'
import { connections, grounded, noAnswer, questions, retrieve, suggestions } from '@/lib/ai/note-learning'
import { edges, conversation, saveTurn, removeThread, threads, preferences } from '@/lib/db/note-workspace'
import { cardKey, deck, gradeCard, library, linkNotes } from '@/lib/db/note-learning'
import { writeNote, removeNote } from '@/lib/db/study-notes'

const {sql,admin} = vi.hoisted(() => ({sql:vi.fn(),admin:vi.fn(async ():Promise<number|null> => 3)}))
vi.mock('@/lib/db/_core',() => ({sql}))
vi.mock('@/lib/auth',() => ({getAdminAccountId:admin}))
vi.mock('@/lib/auth-rate-limit',() => ({allowAuthAttempt:async () => true}))
const db = new PGlite()
const a = randomUUID(), b = randomUUID(), other = randomUUID(), c = randomUUID()
const quiz = {question:'如何产生高电平？',answer:'释放线路，由上拉电阻拉高。'}
const url = 'https://example.org/api/admin/notes/learn'
const post = (data:object,origin='https://example.org') => POST(new NextRequest(url,{
  method:'POST',headers:{origin},body:JSON.stringify({owner:3,id:a,...data}),
}))
function draft(title:string,text:string) {
  return {...blank(),title,folder:'课程',body:{type:'doc',content:[{type:'paragraph',content:[{type:'text',text}]}]}}
}
beforeAll(async () => {
  await db.exec('CREATE TABLE users(id int PRIMARY KEY); INSERT INTO users VALUES (3),(4);')
  for (const migration of ['064_study_notes','065_study_captures','066_study_learning','067_study_workspace','068_study_home','069_study_tags','070_study_recovery']) {
    await db.exec(readFileSync('supabase/migrations/'+migration+'.sql','utf8'))
  }
  await db.exec('INSERT INTO study_note_spaces (id,account_id) VALUES (3,3),(4,4)')
  sql.mockImplementation(async (parts:TemplateStringsArray,...params:unknown[]) => {
    const q = parts.reduce((out,part,i) => out+(i?'$'+i:'')+part,'')
    return (await db.query(q,params)).rows
  })
  await writeNote(3,a,0,{...draft('GPIO 开漏输出','开漏输出需要上拉电阻，高电平依赖上拉。'),quiz:[quiz]})
  await writeNote(3,b,0,draft('I²C 总线','SDA 使用开漏输出，需要上拉电阻。'))
  await writeNote(3,c,0,draft('分治算法','二分查找需要有序数组。'))
  await writeNote(4,other,0,draft('保密课程','跨账号正文'))
},30000)
afterAll(async () => { await db.close() })

it('matches concrete shared topics, including the end of a long note, not just folders',async () => {
  const rows = await library(3,a)
  expect(rows).toHaveLength(3)
  expect(connections(rows.find(n => n.id===a)!,rows).related.map(n => n.id)).toEqual([b])
  const target = rows.find(n => n.id===c)!
  target.text = '空白。'.repeat(1500)+target.text
  const passages = retrieve(rows,a,'二分查找有什么要求？','')
  expect(passages[0].text).toContain('有序数组')
  expect(passages[0].id).toBe(c)
  expect((await library(3,a,true)).map(n=>n.id)).toEqual([a])
})

it('rejects invented or out-of-range references and uses only trusted titles and ids', () => {
  const sources = [{id:a,title:'GPIO',text:'开漏需要上拉电阻。'}]
  const response = (index:number,quote:string) => grounded({answer:'开漏',sources:[{index,quote,id:other}]},sources)
  expect(response(1,'开漏').sources[0].id).toBe(a)
  expect(response(0,'开漏')).toEqual(noAnswer)
  expect(response(1,'推挽')).toEqual(noAnswer)
  expect(grounded({answer:'猜测',sources:[]},sources)).toEqual(noAnswer)
  expect(suggestions({links:[{index:9,reason:'错误'}]},sources)).toEqual([])
  expect(questions({quiz:[{...quiz,quote:'不存在'}]},sources[0].text)).toEqual([])
})

it('requires a current owner, rejects cross-origin writes, and sends only scoped text to DeepSeek',async () => {
  admin.mockResolvedValueOnce(null)
  expect((await GET(new Request(url+'?type=deck'))).status).toBe(401)
  expect((await post({type:'link',other:b},'https://elsewhere.org')).status).toBe(403)
  expect((await post({type:'ask',owner:4})).status).toBe(401)
  expect((await post({type:'link',other,enabled:true})).status).toBe(404)
  const fetcher = vi.fn(async (_url:string,_init:RequestInit) => Response.json({choices:[{message:{content:
    JSON.stringify({answer:'需要上拉',sources:[{index:1,quote:'需要上拉电阻'}]})}}]}))
  vi.stubGlobal('fetch',fetcher)
  vi.stubEnv('OPENCODE_GO_API_KEY','unit-test')
  try {
    const args = {type:'ask',question:'如何实现高电平？',previous:'',range:'one'}
    expect((await post({...args,id:other})).status).toBe(404)
    const result = await (await post(args)).json()
    expect(result.sources[0].id).toBe(a)
    expect((await conversation(3,result.id))?.messages[0].sources).toEqual(result.sources)
    expect(fetcher).toHaveBeenCalledTimes(1)
    const sent = String(fetcher.mock.calls[0][1].body)
    expect(sent).not.toContain('跨账号正文')
    expect(sent).not.toContain('SDA')
    expect(sent).not.toContain(a)
    await linkNotes(3,a,b,true)
    const linked = await post({...args,range:'linked',question:'两篇笔记的联系是什么？'})
    expect(linked.status).toBe(200)
    const linkedPrompt = String(fetcher.mock.calls[1][1].body)
    expect(linkedPrompt).toContain('SDA')
    expect(linkedPrompt).not.toContain('二分查找')
    expect((await post({...args,range:'all',thread:result.id,turns:1})).status).toBe(409)
    expect((await post({...args,thread:result.id,turns:1,question:'那释放后呢？'})).status).toBe(200)
    const continued = JSON.parse(String(fetcher.mock.calls[2][1].body))
    expect(JSON.parse(continued.messages[1].content).previous).toEqual({question:args.question,answer:result.answer})
    expect((await post({...args,thread:result.id,turns:1})).status).toBe(409)
    await linkNotes(3,a,b,false)
  } finally { vi.unstubAllGlobals(); vi.unstubAllEnvs() }
})

it('stores one symmetric link, unlinks from either end and hides links in trash but retains them for recovery',async () => {
  expect(await linkNotes(3,a,a,true)).toBe(false)
  await linkNotes(3,a,b,true)
  await linkNotes(3,b,a,true)
  expect(await edges(4)).toEqual([])
  expect(await edges(3)).toHaveLength(1)
  expect((await library(3,a)).filter(n=>n.linked).map(n=>n.id)).toEqual([b])
  expect((await library(3,b)).filter(n=>n.linked).map(n=>n.id)).toEqual([a])
  await linkNotes(3,b,a,false)
  expect((await library(3,a)).some(n=>n.linked)).toBe(false)
  await linkNotes(3,a,b,true)
  await removeNote(3,b,1)
  expect(await edges(3)).toHaveLength(0)
  expect((await db.query('SELECT * FROM study_note_links')).rows).toHaveLength(1)
})

it('schedules per-question practice and rejects replay, tampering and foreign grades',async () => {
  const key = cardKey(quiz)
  expect((await deck(3,null)).due).toBe(1)
  expect((await deck(4,null)).total).toBe(0)
  expect(await gradeCard(4,a,key,0,'again')).toBe(false)
  expect(await gradeCard(3,a,'untrusted',0,'again')).toBe(false)
  expect(await gradeCard(3,a,key,0,'again')).toBe(true)
  expect(await gradeCard(3,a,key,0,'good')).toBe(false)
  expect(await gradeCard(3,a,key,1,'good')).toBe(false)
  const scheduled = await deck(3,a)
  expect(scheduled.due).toBe(0)
  expect(scheduled.completed).toBe(1)
  expect(scheduled.introduced).toBe(1)
  expect((await deck(3,a,scheduled.next!+1000)).cards[0].attempts).toBe(1)
  await db.exec("UPDATE study_note_reviews SET due_at=now()-interval '1 minute'")
  expect(await gradeCard(3,a,key,1,'good')).toBe(true)
  expect((await deck(3,null)).completed).toBe(1)
  expect(interval(4320,'good')).toBeGreaterThan(interval(4320,'hard'))
  expect(interval(4320,'again')).toBe(10)
  await writeNote(3,a,1,{...blank(),quiz:[{...quiz,answer:'更新的答案'}]})
  expect((await deck(3,a)).cards[0].attempts).toBe(0)
})

it('isolates, searches and paginates conversations, guarding stale writes and deletion',async () => {
  const answer = {answer:'孤立示例',sources:[{id:a,title:'测试',quote:'原始引文'}]}
  const first = await saveTurn(3,'all',null,null,'开始',answer)
  const id = first!.id
  const initial = await conversation(3,id)
  expect(await conversation(4,id)).toBeNull()
  expect(await threads(4,'孤立示例',0)).toEqual([])
  expect((await threads(3,'孤立示例',0))[0].id).toBe(id)
  for(let i=1;i<22;i++) {
    const turn = await saveTurn(3,'all',null,{...initial!,turns:i},'追问'+i,answer)
    expect(turn?.message.seq).toBe(i+1)
  }
  const latest = await conversation(3,id)
  expect(latest?.messages).toHaveLength(20)
  expect((await conversation(3,id,3))?.messages.map(t=>t.seq)).toEqual([2,1])
  expect(await saveTurn(3,'all',null,initial,'过期',answer)).toBeNull()
  expect(await removeThread(3,id,1)).toBe(false)
  expect(await removeThread(4,id,22)).toBe(false)
  expect(await removeThread(3,id,22)).toBe(true)
  expect(await saveTurn(3,'all',null,latest,'失效',answer)).toBeNull()
  expect(await threads(3,'孤立示例',0)).toEqual([])
})

it('validates and persists personal daily limits separately for each owner',async () => {
  const settings={goal:6,newLimit:2,focus:'嵌入式',weakFirst:false}
  expect((await post({id:null,type:'settings',settings:{...settings,newLimit:9}})).status).toBe(400)
  expect((await post({id:null,type:'settings',settings})).status).toBe(200)
  expect(await preferences(3)).toEqual(settings)
  expect((await preferences(4)).goal).toBe(10)
})
