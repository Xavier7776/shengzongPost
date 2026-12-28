import { NextResponse } from 'next/server'
import { withWriteGuard } from '@/lib/security/write-guard'
import { getServerSession } from 'next-auth'
import { createAuthOptions } from '@/lib/authOptions'
import { visitorHash, newVisitor, guestCookie, aiEnabled } from '@/lib/db/note-space'
import { directory, lookupNotebook, readSnapshot } from '@/lib/db/note-snapshot'
import { insights } from '@/lib/db/note-insights'
import { defaults } from '@/features/notes/workspace'
import { manifest } from '@/features/desk/delta'
import type { Overview } from '@/features/notes/insights'

const emptyOverview:Overview = {
  points:[],path:[],weak:[],reviewed:0,due:0,completed:0,goal:defaults.goal,covered:0,generated:null,
}

// Let the directory open independently if the overview needs a slower follow-up query.
async function optionalOverview(task:Promise<Overview | undefined>) {
  let timer:ReturnType<typeof setTimeout> | undefined
  try {
    return await Promise.race([task,new Promise<undefined>(resolve=>{
      timer=setTimeout(()=>resolve(undefined),120)
    })])
  } finally { clearTimeout(timer) }
}

export const POST = withWriteGuard(async request=>{
  const started=performance.now()
  // NextAuth verifies the signed session and password stamp. readSnapshot
  // rechecks users.role before returning any account-owned data.
  const home=request.nextUrl.searchParams.get('home')==='1'
  const mode=home?'home':'library'
  let pending:ReturnType<typeof lookupNotebook>|undefined
  const session=await getServerSession(createAuthOptions(async id=>{
    pending=lookupNotebook(id,mode)
    const result=await pending
    return result?.account?.id===id ? result.account : null
  }))
  const user=session?.user as {id?:string|number;role?:string}|undefined
  const id=Number(user?.id)
  const account=user?.role==='admin' && Number.isSafeInteger(id) && id>0 ? id : null
  const desk=request.nextUrl.searchParams.get('desk')==='1' ? await request.json() : null
  if(desk && (!account || account!==desk.owner))return NextResponse.json({error:'登录账号已变化，请刷新工作台。'},
    {status:403,headers:{'Cache-Control':'private, no-store'}})
  const hash=account?null:visitorHash(request)
  const verified=performance.now()
  const joined=await pending
  const snapshot=account && joined?.registered && joined.snapshot.owner===account ? joined.snapshot
    : account || hash ? await readSnapshot(account,hash,mode) : undefined
  if(account && !snapshot)return NextResponse.json({error:'登录权限已更改，请刷新页面。'},
    {status:403,headers:{'Cache-Control':'private, no-store'}})
  const visitor=snapshot?null:await newVisitor(request)
  if(!snapshot && !visitor) return NextResponse.json({error:'访客访问频繁，请稍后重试。'},{status:429,headers:{'Cache-Control':'private, no-store'}})
  const token=visitor?.token
  const data=snapshot?directory(snapshot):{owner:visitor!.owner,entries:[],pending:[],initial:null}
  const fetched=performance.now()
  const overview=!home?undefined:!snapshot?emptyOverview:await optionalOverview(
    insights(data.owner,snapshot).then(data=>data.overview).catch(()=>undefined))
  const known=manifest(desk?.known)
  const delta=desk ? {
    order:data.entries.map(item=>item.id),
    entries:data.entries.filter(item=>known[item.id]!==item.revision),
    initial:data.initial && data.initial.id===desk.initial && known[data.initial.id]===data.initial.revision
      ? undefined : data.initial,
  } : undefined
  const result=NextResponse.json({...data,...delta,overview,
    aiAvailable:aiEnabled(data.owner) && Boolean(process.env.OPENCODE_GO_API_KEY?.trim())},
    {headers:{'Cache-Control':'private, no-store'}})
  const finished=performance.now()
  result.headers.set('Server-Timing',[
    'auth;dur='+Math.round(verified-started),
    'workspace;dur='+Math.round(fetched-verified),
    'overview;dur='+Math.round(finished-fetched),
    'session;dur='+Math.round(finished-started),
  ].join(', '))
  if (token) result.cookies.set(guestCookie,token,{httpOnly:true,sameSite:'lax',secure:process.env.NODE_ENV==='production',
    path:'/',maxAge:3600*24*365})
  return result
},{maxBytes:1024*1024})
