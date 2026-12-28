// @vitest-environment node
import { randomUUID,randomBytes,createHash } from 'node:crypto'
import sharp from 'sharp'
import { fingerprint } from '@/lib/ai/note-image'
import { attachImage,readImage,removeNote,removeImage } from '@/lib/db/study-notes'
import { history,restoreVersion,stageImage,removedCount,restoreImages } from '@/lib/db/study-captures'
import { edges,saveTurn,setPreferences,threads } from '@/lib/db/note-workspace'
import { trash,recycle,snapshot,readPart,storePart,replaceSnapshot } from '@/lib/db/note-recovery'
import { validateParts } from '@/lib/note-backup'
import { readFileSync } from 'node:fs'
import { NextRequest } from 'next/server'
import { PGlite } from '@electric-sql/pglite'
import { afterAll, beforeAll, expect, it, vi } from 'vitest'
import { GET as read } from '@/app/api/admin/notes/route'
import { POST as collection } from '@/app/api/admin/notes/library/route'
import { readMarkdown, writeMarkdown } from '@/lib/note-markdown'
import { plain } from '@/features/notes/organize'
import { seedExamples } from './note-fixtures'
import { POST as session } from '@/app/api/admin/notes/session/route'
import { POST as overview } from '@/app/api/admin/notes/insights/route'
import { noteOwner } from '@/lib/db/note-space'
import { insights, markStep, saveDigest } from '@/lib/db/note-insights'
import * as summaries from '@/lib/db/note-insights'
import { loadNote, writeNote } from '@/lib/db/study-notes'
import { cardKey, deck, gradeCard } from '@/lib/db/note-learning'
import { blank, type Saved } from '@/features/notes/model'
import { diagnose, parseDigest, recommend, type Attempt } from '@/features/notes/insights'

const {sql,admin}=vi.hoisted(()=>({sql:vi.fn(),admin:vi.fn(async():Promise<number|null>=>null)}))
vi.mock('@/lib/db/_core',()=>({sql}))
vi.mock('@/lib/auth',()=>({getAdminAccountId:async()=>null}))
vi.mock('@/lib/authOptions',()=>({createAuthOptions:()=>({})}))
vi.mock('next-auth',()=>({getServerSession:async()=>{
  const id=await admin()
  return id?{user:{id,role:'admin'}}:null
}}))
vi.mock('@/lib/auth-rate-limit',async importOriginal=>({
  ...await importOriginal<typeof import('@/lib/auth-rate-limit')>(),allowAuthAttempt:async()=>true,
}))
const db=new PGlite()
const existing=randomUUID()
function request(cookie='',payload:object={}) {
  const origin='https://example.org'
  return new NextRequest(origin+'/api/admin/notes/',{method:'POST',headers:{origin,cookie},body:JSON.stringify(payload)})
}
function homeRequest(cookie='') {
  const origin='https://example.org'
  return new NextRequest(origin+'/api/admin/notes/session?home=1',{method:'POST',headers:{origin,cookie},body:'{}'})
}
async function guest() {
  await db.exec('TRUNCATE auth_rate_limits')
  const response=await session(request())
  expect(response.status).toBe(200)
  const set=response.headers.get('set-cookie')!
  expect(set).toMatch(/HttpOnly/i)
  const fresh=await response.json()
  expect(fresh).toMatchObject({entries:[],initial:null,pending:[]})
  const owner:number=fresh.owner
  const cookie=set.split(';')[0]
  await seedExamples(owner)
  const {initial}=await (await session(request(cookie))).json() as {initial:Saved}
  return {owner,initial,cookie}
}
beforeAll(async()=>{
  vi.stubEnv('AUTH_RATE_LIMIT_SECRET','isolated-note-test')
  await db.exec("CREATE TABLE users(id int PRIMARY KEY,email text,password text,role text DEFAULT 'admin'); INSERT INTO users(id) VALUES (3),(4);")
  const migrate=(name:string)=>db.exec(readFileSync('supabase/migrations/'+name+'.sql','utf8'))
  await migrate('055_auth_rate_limits')
  for(const file of ['064_study_notes','065_study_captures','066_study_learning','067_study_workspace']) await migrate(file)
  sql.mockImplementation(async(parts:TemplateStringsArray,...params:unknown[])=>{
    const q=parts.reduce((out,part,i)=>out+(i?'$'+i:'')+part,'')
    return (await db.query(q,params)).rows
  })
  await writeNote(3,existing,0,{...blank(),title:'私人笔记'})
  await migrate('068_study_home')
  await migrate('068_study_home')
  await migrate('069_study_tags')
  await migrate('070_study_recovery')
},30000)
afterAll(async()=>{vi.unstubAllEnvs();await db.close()})

it('enforces both guest quotas before allocation in one statement and resets expired windows',async()=>{
  await db.exec('TRUNCATE auth_rate_limits')
  sql.mockClear()
  const first=await session(homeRequest())
  expect(first.status).toBe(200)
  expect(sql).toHaveBeenCalledTimes(1)
  const count=async()=>(await db.query('SELECT count(*) AS n FROM study_note_spaces')).rows[0]
  const before=await count()
  for(const [scope,limit] of [['note-guest.ip',12],['note-guest.account',300]] as const) {
    await db.query('UPDATE auth_rate_limits SET hit_count=CASE WHEN scope=$1 THEN $2::int ELSE 1 END',[scope,limit])
    const response=await session(homeRequest())
    expect(response.status).toBe(429)
    expect(response.headers.get('set-cookie')).toBeNull()
    expect(await count()).toEqual(before)
  }
  await db.exec("UPDATE auth_rate_limits SET window_started_at=now()-interval '2 hours'")
  expect((await session(homeRequest())).status).toBe(200)
  expect((await db.query('SELECT hit_count FROM auth_rate_limits')).rows).toEqual([{hit_count:1},{hit_count:1}])
})

it('requires the live administrator role before registering or reading a signed account',async()=>{
  const guestSpace=await guest()
  await db.exec("UPDATE users SET role='user' WHERE id=4")
  admin.mockResolvedValueOnce(4)
  const denied=await session(homeRequest(guestSpace.cookie))
  expect(denied.status).toBe(403)
  expect(denied.headers.get('set-cookie')).toBeNull()
  expect((await db.query('SELECT id FROM study_note_spaces WHERE id=4')).rows).toEqual([])
  await db.exec("UPDATE users SET role='admin' WHERE id=4")
  admin.mockResolvedValueOnce(4)
  expect(await (await session(homeRequest(guestSpace.cookie))).json()).toMatchObject({owner:4,entries:[]})
  await writeNote(4,randomUUID(),0,{...blank(),title:'仅限管理员'})
  await db.exec("UPDATE users SET role='user' WHERE id=4")
  admin.mockResolvedValueOnce(4)
  expect((await session(homeRequest(guestSpace.cookie))).status).toBe(403)
  await db.exec("UPDATE users SET role='admin' WHERE id=4")
})

it('preserves legacy notes, prefers authenticated sessions and cascades user deletion',async()=>{
  const a=await guest()
  admin.mockResolvedValueOnce(3)
  const login=await session(request(a.cookie))
  expect((await login.json()).initial.title).toBe('私人笔记')
  expect(await loadNote(a.owner,existing)).toBeNull()
  await db.exec('DELETE FROM users WHERE id=3')
  expect(await loadNote(3,existing)).toBeNull()
  expect(await noteOwner(request(a.cookie))).toBe(a.owner)
})
it('includes the authenticated overview only when starting on the home screen',async()=>{
  const {owner,cookie}=await guest()
  sql.mockClear()
  const result=await session(homeRequest(cookie))
  expect(sql).toHaveBeenCalledTimes(1)
  expect(result.headers.get('server-timing')).toMatch(/session;dur=\d+/)
  expect(result.headers.get('cache-control')).toBe('private, no-store')
  const data=await result.json()
  expect(data.overview).toEqual((await insights(owner)).overview)
  expect(data).not.toHaveProperty('study')
  for(const entry of data.entries) {
    expect(entry).not.toHaveProperty('body')
    expect(entry).not.toHaveProperty('quiz')
    expect(entry).not.toHaveProperty('images')
  }
  expect(await (await session(request(cookie))).json()).not.toHaveProperty('overview')
  const fresh=await (await session(homeRequest())).json()
  expect(fresh.owner).not.toBe(owner)
  expect(fresh.overview).toEqual((await insights(fresh.owner)).overview)
})
it('keeps empty libraries private and preserves custom review goals and pending captures',async()=>{
  const a=await guest(),b=await guest()
  await db.query('UPDATE study_notes SET deleted_at=now() WHERE user_id=$1',[a.owner])
  await setPreferences(a.owner,{goal:21,newLimit:5,focus:'',weakFirst:true})
  await stageImage(a.owner,randomUUID(),'private screenshot','hash')
  const response=await session(homeRequest(a.cookie))
  const body=await response.json()
  expect(body).toMatchObject({owner:a.owner,entries:[],initial:null,overview:{goal:21,covered:0}})
  expect(body.pending).toHaveLength(1)
  expect(body.pending[0]).not.toHaveProperty('image')
  expect((await (await session(homeRequest(b.cookie))).json()).pending).toEqual([])
})

it('keeps the directory available if overview generation fails or stalls',async()=>{
  const {cookie,initial}=await guest()
  const calculate=vi.spyOn(summaries,'insights')
  try {
    calculate.mockRejectedValueOnce(new Error('unavailable')).mockImplementationOnce(()=>new Promise(()=>{}))
    for(let i=0;i<2;i++) {
      const result=await (await session(homeRequest(cookie))).json()
      expect(result.initial).toEqual(initial)
      expect(result).not.toHaveProperty('overview')
    }
  } finally { calculate.mockRestore() }
})
it('loads the latest live note and its image IDs together with the directory',async()=>{
  const {cookie,owner,initial}=await guest()
  const image=randomUUID()
  await attachImage(owner,initial.id,image,'original','hash')
  const deleted=randomUUID()
  await writeNote(owner,deleted,0,{...blank(),title:'已删除'})
  await removeNote(owner,deleted,1)
  sql.mockClear()
  const result=await session(request(cookie))
  expect(result.headers.get('cache-control')).toBe('private, no-store')
  const {entries,initial:latest}=await result.json()
  expect(sql).toHaveBeenCalledTimes(1) // visitor lookup, directory, latest note and inbox
  expect(entries).toHaveLength(3)
  expect(entries[0]).toMatchObject({id:initial.id,cover:image})
  expect(entries[0]).not.toHaveProperty('body')
  expect(latest).toEqual(await loadNote(owner,initial.id))
})
it('keeps older priority notes and fills empty excerpts without loading every body on startup',async()=>{
  const {owner,initial}=await guest()
  for(let i=0;i<16;i++) {
    const draft=blank()
    if(i<14) draft.body=initial.body
    await writeNote(owner,randomUUID(),0,{...draft,title:'笔记 '+i})
  }
  await gradeCard(owner,initial.id,cardKey(initial.quiz[0]),0,'again')
  sql.mockClear()
  const {selected}=await insights(owner)
  const firstRead=(await sql.mock.results[0].value)[0].notes
  expect(firstRead).toHaveLength(19)
  expect(firstRead.filter((row:{body:unknown})=>row.body)).toHaveLength(10)
  expect(selected).toHaveLength(10)
  expect(selected[0].id).toBe(initial.id)
  expect(selected.every(n=>n.text && !['笔记 14','笔记 15'].includes(n.title))).toBe(true)
})
it('does not accept another visitor’s id, steps, cookie guesses or private notes',async()=>{
  const a=await guest(),b=await guest()
  expect(a.owner).toBeLessThan(0)
  expect(a.owner).not.toBe(b.owner)
  expect(await noteOwner(request('study-visitor='+a.owner))).toBeNull()
  expect((await session(request(a.cookie))).headers.get('set-cookie')).toBeNull()
  expect((await overview(request(b.cookie,{owner:a.owner,type:'read'}))).status).toBe(401)
  expect(await markStep(b.owner,a.initial.id,1,true)).toBe(false)
  expect((await insights(a.owner)).overview.path).toHaveLength(3)
})
it('matches the review queue for duplicate cards, new limits, future reviews and retries after reaching the goal',async()=>{
  const {owner,initial}=await guest()
  const card=initial.quiz[0]
  await writeNote(owner,initial.id,initial.revision,{...initial,quiz:[card,card]})
  const compare=async()=>{
    const {overview}=await insights(owner)
    const {completed,due}=await deck(owner,null)
    expect(overview).toMatchObject({completed,due})
  }
  await setPreferences(owner,{goal:100,newLimit:100,weakFirst:true,focus:''})
  await compare()
  await setPreferences(owner,{goal:1,newLimit:1,weakFirst:true,focus:''})
  await compare()
  expect(await gradeCard(owner,initial.id,cardKey(card),0,'again')).toBe(true)
  await compare()
  await db.query('UPDATE study_note_reviews SET due_at=now() WHERE user_id=$1',[owner])
  await compare()
  await setPreferences(owner,{goal:5,newLimit:2,weakFirst:false,focus:''})
  await compare()
})

it('prioritizes a struggled question and invalidates cached summaries and progress after edits',async()=>{
  const {owner}=await guest()
  const before=await insights(owner)
  expect(before.overview.weak).toEqual([])
  const item=before.selected.at(-1)!
  const note=(await loadNote(owner,item.id))!
  expect(await gradeCard(owner,item.id,cardKey(note.quiz[0]),0,'again')).toBe(true)
  const after=await insights(owner)
  expect(after.overview.weak[0].question).toBe(note.quiz[0].question)
  expect(after.overview.path[0].id).toBe(item.id)
  expect(after.fingerprint).not.toBe(before.fingerprint)
  await saveDigest(owner,after.fingerprint,{points:after.overview.points,path:after.overview.path})
  expect(await markStep(owner,item.id,item.revision,true)).toBe(true)
  const cached=(await insights(owner)).overview
  expect(cached.generated).toBeTruthy()
  expect(cached.path[0].done).toBe(true)
  await writeNote(owner,item.id,item.revision,{...note,title:'更新'})
  const changed=(await insights(owner)).overview
  expect(changed.generated).toBeNull()
  expect(changed.path[0].done).toBe(false)
  expect(await markStep(owner,item.id,item.revision,true)).toBe(false)
})
it('filters fabricated citations, ignores model-provided ids, and drops resolved weaknesses',async()=>{
  const {selected}=await insights((await guest()).owner)
  const path=recommend(selected,[],[],'')
  const quote=selected[0].text.slice(0,10)
  const parse=(quote:string)=>parseDigest({points:[{index:1,point:'结论',quote,id:existing}],path:[]},selected,path)
  expect(parse('无依据')).toBeNull()
  expect(parse(quote)?.points[0].id).toBe(selected[0].id)
  const run=(ratings:Attempt['rating'][])=>diagnose(selected,ratings.map((rating,at)=>({
    id:selected[0].id,question:'测试',key:'q',rating,at,
  }))).weak.length
  expect(run(['hard','again','good'])).toBe(1)
  expect(run(['hard','again','good','good'])).toBe(0)
})

it('round-trips metadata, code, quotes, lists, bold and quizzes as inert markdown',()=>{
  const file={name:'备忘.md',text:'---\nfolder: 算法\ntags: [树, 图]\n---\n# 深度搜索\n\n> **栈**\n\n- 根节点\n- 孩子\n\n~~~js\nvisit(root)\n~~~'}
  const a=readMarkdown(file)
  expect(a.tags).toEqual(['树','图'])
  expect(a.body.content?.map(n=>n.type)).toEqual(['blockquote','bulletList','codeBlock'])
  a.quiz=[{question:'遍历',answer:'DFS'}]
  expect(readMarkdown({...file,text:writeMarkdown(a)})).toEqual(a)
  const image=readMarkdown({name:'test.md',text:'![封面](https://example.org/image)\n\n<script>alert(1)</script>'})
  expect(plain(image.body)).toContain('封面')
  expect(JSON.stringify(image.body)).not.toContain('"type":"image"')
})

it('searches text and code, validates versioned batch operations and isolates exports',async()=>{
  const a=await guest(),b=await guest()
  const post=(payload:object)=>collection(request(a.cookie,{owner:a.owner,...payload}))
  const files=[{name:'笔记一.md',text:'第一篇笔记内容'}, {name:'笔记二.md',text:'# 第二篇\n\n~~~js\nfunction visitRoot() {}\n~~~'}]
  const imported=await post({type:'import',files})
  expect(imported.status).toBe(200)
  const items=await imported.json() as Saved[]
  expect(items).toHaveLength(5)
  const rows=items.slice(0,2).map(n=>({id:n.id,revision:n.revision,tags:['语法'],folder:'基础'}))
  expect(await markStep(a.owner,rows[0].id,rows[0].revision,true)).toBe(true)
  expect((await post({type:'edit',rows})).status).toBe(200)
  expect((await insights(a.owner)).selected.find(n=>n.id===rows[0].id)?.done).toBe(true)
  const matches=await (await post({type:'search',query:'语法 visitroot'})).json()
  expect(matches).toHaveLength(1)
  expect(matches[0].excerpt).toContain('visitRoot')
  expect((await post({type:'delete',rows})).status).toBe(409)
  const fresh=rows.map(n=>({...n,revision:2}))
  const mixed=[fresh[0],{id:b.initial.id,revision:1}]
  expect((await post({type:'delete',rows:mixed})).status).toBe(409)
  expect((await post({type:'export',rows:mixed})).status).toBe(409)
  const exported=await (await post({type:'export',rows:fresh})).json()
  expect(exported).toHaveLength(2)
  expect(exported[0].text).toContain('语法')
  expect((await post({type:'delete',rows:fresh})).status).toBe(200)
  expect(await loadNote(a.owner,fresh[0].id)).toBeNull()
  expect(await loadNote(b.owner,b.initial.id)).not.toBeNull()
})
it('rejects an invalid import as a whole and rejects duplicate selection or invalid tags',async()=>{
  const {owner,cookie,initial}=await guest()
  const post=(payload:object)=>collection(request(cookie,{owner,...payload}))
  const row={id:initial.id,revision:initial.revision}
  expect((await post({type:'import',files:[{name:'a.md',text:'正常'},{name:'b.md',text:''}]})).status).toBe(400)
  expect((await post({type:'delete',rows:[row,row]})).status).toBe(400)
  expect((await post({type:'edit',rows:[{...row,tags:['a','A']}]})).status).toBe(400)
  expect((await (await post({type:'search',query:''})).json())).toHaveLength(3)
})

it('returns only requested live excerpts from the same space and revision',async()=>{
  const {owner,cookie,initial}=await guest()
  const other=await guest()
  const preview=(rows:unknown[])=>collection(request(cookie,{owner,type:'previews',rows}))
  const row={id:initial.id,revision:initial.revision}
  const response=await preview([row,{id:other.initial.id,revision:other.initial.revision}])
  expect(response.headers.get('cache-control')).toContain('no-store')
  expect(await response.json()).toEqual([{id:row.id,excerpt:expect.stringContaining('推挽输出')}])
  expect(await (await preview([{...row,revision:row.revision+1}])).json()).toEqual([])
  expect((await preview([row,row])).status).toBe(400)
  expect((await preview([{...row,revision:0}])).status).toBe(400)
  expect((await preview(Array.from({length:25},()=>({id:randomUUID(),revision:1})))).status).toBe(400)
  expect((await collection(request(other.cookie,{owner,type:'previews',rows:[row]}))).status).toBe(401)
  await removeNote(owner,row.id,row.revision)
  expect(await (await preview([row])).json()).toEqual([])
})

it('finds Chinese text across formatting boundaries and preserves case-insensitive search',async()=>{
  const {owner,cookie}=await guest()
  const id=randomUUID()
  const body={type:'doc',content:[{type:'paragraph',content:[
    {type:'text',text:'跨'},{type:'text',text:'样式',marks:[{type:'bold'}]},{type:'text',text:'检索'}
  ]}]}
  await writeNote(owner,id,0,{...blank(),body,title:'Notebook'})
  for(const query of ['notebook 跨样式检索','NOTEBOOK']) {
    expect(await (await collection(request(cookie,{owner,type:'search',query}))).json())
      .toMatchObject([{id,excerpt:'跨样式检索'}])
  }
})

it('serves smaller private thumbnails without changing original downloads',async()=>{
  const {owner,initial,cookie}=await guest()
  const imageId=randomUUID()
  const bytes=await sharp({create:{width:1024,height:800,channels:3,background:'white'}}).png().toBuffer()
  await attachImage(owner,initial.id,imageId,'data:image/png;base64,'+bytes.toString('base64'),'hash')
  const url='https://example.org/api/admin/notes?id='+initial.id+'&imageId='+imageId
  const get=(who:string,suffix:string)=>read(new Request(url+suffix,{headers:{cookie:who}}))
  expect((await get((await guest()).cookie,'&thumbnail=1')).status).toBe(404)
  const response=await get(cookie,'&thumbnail=1')
  expect(response.headers.get('cache-control')).toContain('no-store')
  expect(response.headers.get('content-type')).toBe('image/webp')
  const small=Buffer.from(await response.arrayBuffer())
  expect(small.length).toBeLessThan(bytes.length)
  expect((await sharp(small).metadata()).height).toBe(280)
  expect(Buffer.from(await (await get(cookie,'')).arrayBuffer()).equals(bytes)).toBe(true)
})

it('keeps the default preview focused on the note and still finds quiz answers',async()=>{
  const {owner,cookie}=await guest()
  const search=async(query:string)=>(await collection(request(cookie,{owner,type:'search',query}))).json()
  const notes=await search('')
  expect(notes[0].excerpt).toContain('推挽输出')
  expect(notes[0].excerpt).not.toContain('要依靠外部上拉')
  const matches=await search('要依靠外部上拉')
  expect(matches).toHaveLength(1)
  expect(matches[0].excerpt).toContain('要依靠外部上拉')
})

it('keeps trashed notes out of study flows and restores associations, versions and original bytes',async()=>{
  const {owner,initial:n}=await guest()
  const b=await guest()
  const image=randomUUID()
  await attachImage(owner,n.id,image,'original','hash')
  await saveTurn(owner,'one',n.id,null,'问题',{answer:'回答',sources:[]})
  await writeNote(owner,n.id,1,{...n,title:'改名后'})
  expect((await history(owner,n.id))[0].title).toBe(n.title)
  expect(await removeNote(owner,n.id,2)).toBeTruthy()
  expect(await readImage(owner,n.id,image)).toBeUndefined()
  expect((await insights(owner)).selected).toHaveLength(2)
  expect(await edges(owner)).toHaveLength(1)
  expect(await threads(owner,'',0)).toHaveLength(0)
  const list=await trash(owner)
  expect(list[0].images).toBe(1)
  expect(await recycle(b.owner,list,true)).toBe(false)
  expect(await recycle(owner,list,false)).toBe(true)
  expect(await recycle(owner,list,true)).toBe(false)
  expect(await threads(owner,'',0)).toHaveLength(1)
  expect(await edges(owner)).toHaveLength(2)
  expect(await readImage(owner,n.id,image)).toBe('original')
  expect(await removeImage(owner,n.id,image,3)).toBeTruthy()
  expect(await readImage(owner,n.id,image)).toBeUndefined()
  await restoreVersion(owner,n.id,4,1)
  expect(await loadNote(owner,n.id)).toMatchObject({title:n.title,images:[image]})
  expect(await readImage(owner,n.id,image)).toBe('original')
  expect((await history(owner,n.id)).some(v=>v.title==='改名后')).toBe(true)
  await removeNote(owner,n.id,5)
  expect(await recycle(owner,await trash(owner),true)).toBe(true)
  expect(await trash(owner)).toHaveLength(0)
  expect((await db.query('select id from study_note_images where note_id=$1',[n.id])).rows).toHaveLength(0)
})

it('recovers removed originals independently even after the old version has expired',async()=>{
  const {owner,initial:n}=await guest()
  const image=randomUUID()
  await attachImage(owner,n.id,image,'original','hash')
  await removeImage(owner,n.id,image,1)
  for(let rev=2;rev<=32;rev++) await writeNote(owner,n.id,rev,{...n,title:'编辑 '+rev})
  expect(await history(owner,n.id)).toHaveLength(30)
  expect(await removedCount(owner,n.id)).toBe(1)
  expect(await restoreImages(owner,n.id,32)).toBeUndefined()
  expect(await restoreImages(owner,n.id,33)).toMatchObject({revision:34})
  expect(await loadNote(owner,n.id)).toMatchObject({title:'编辑 32',images:[image]})
  expect(await removedCount(owner,n.id)).toBe(0)
  await removeImage(owner,n.id,image,34)
  expect((await db.query('select revision from study_note_versions where note_id=$1',[n.id])).rows).toHaveLength(30)
})

it('round-trips a multi-part workspace including inbox, trash and screenshots with integrity and conflict checks',async()=>{
  const a=await guest(),b=await guest()
  const pixels=randomBytes(400*400*3)
  const png=await sharp(pixels,{raw:{width:400,height:400,channels:3}}).png().toBuffer()
  const image='data:image/png;base64,'+png.toString('base64')
  const id=randomUUID(),hash=(await fingerprint(image))!
  await attachImage(a.owner,a.initial.id,id,image,hash)
  await stageImage(a.owner,randomUUID(),image,hash)
  await writeNote(a.owner,a.initial.id,1,{...a.initial,title:'备份笔记'})
  await saveTurn(a.owner,'one',a.initial.id,null,'原始问题',{answer:'原始回答',sources:[]})
  await removeNote(a.owner,a.initial.id,2)
  const source=await snapshot(a.owner)
  expect(source.parts).toBeGreaterThan(2)
  expect(await readPart(b.owner,source.transfer,0)).toBeUndefined()
  const transfer=randomUUID()
  for(let i=0;i<source.parts;i++)await storePart(b.owner,transfer,i,await readPart(a.owner,source.transfer,i))
  expect(await validateParts(b.owner,transfer,source.parts,'0'.repeat(64))).toBeNull()
  expect(await validateParts(b.owner,transfer,source.parts,source.hash)).toMatchObject({notes:2,trash:1,images:2,versions:1,threads:1})
  const before=await snapshot(b.owner)
  await writeNote(b.owner,b.initial.id,1,{...b.initial,title:'并发编辑'})
  expect(await replaceSnapshot(b.owner,transfer,source.hash,before.hash)).toBe(false)
  expect((await loadNote(b.owner,b.initial.id))?.title).toBe('并发编辑')
  expect(await replaceSnapshot(b.owner,transfer,source.hash,(await snapshot(b.owner)).hash)).toBe(true)
  expect((await snapshot(b.owner)).hash).toBe(source.hash)
  expect(await recycle(b.owner,await trash(b.owner),false)).toBe(true)
  const restored=await readImage(b.owner,a.initial.id,id)
  expect(createHash('sha256').update(Buffer.from(restored!.split(',')[1],'base64')).digest('hex')).toBe(createHash('sha256').update(png).digest('hex'))
  expect(await threads(b.owner,'',0)).toHaveLength(1)
  expect(await history(b.owner,a.initial.id)).toHaveLength(1)
  expect(await trash(a.owner)).toHaveLength(1)
},30000)
