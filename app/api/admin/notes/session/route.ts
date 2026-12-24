import { NextResponse } from 'next/server'
import { withWriteGuard } from '@/lib/security/write-guard'
import { allowAuthAttempt } from '@/lib/auth-rate-limit'
import { noteOwner, newVisitor, guestCookie, registerAccount, aiEnabled } from '@/lib/db/note-space'
import { noteIndex } from '@/lib/db/study-notes'
import { inbox } from '@/lib/db/study-captures'
import { insights } from '@/lib/db/note-insights'
import { defaults } from '@/features/notes/workspace'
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
  let owner = await noteOwner(request)
  let token = ''
  if (!owner) {
    if (!await allowAuthAttempt(request,'note-guest','visitors')) return NextResponse.json({error:'访客访问频繁，请稍后重试。'},{status:429})
    const visitor = await newVisitor()
    token = visitor.token
    owner = visitor.owner
  }
  const home=request.nextUrl.searchParams.get('home')==='1'
  const summary=home && !token ? insights(owner).then(data=>data.overview).catch(()=>undefined) : undefined
  // A newly allocated guest space is empty. Existing spaces can be read while
  // ensuring the account exists, but all writes must finish before we respond.
  const [{entries,initial},pending] = token ? [{entries:[],initial:null},[]] : await Promise.all([
    noteIndex(owner,true), inbox(owner), owner>0 ? registerAccount(owner) : undefined,
  ])
  const overview=summary ? await optionalOverview(summary) : home ? emptyOverview : undefined
  const result = NextResponse.json({owner,entries,pending,initial,overview,
    aiAvailable:aiEnabled(owner) && Boolean(process.env.OPENCODE_GO_API_KEY?.trim())},
    {headers:{'Cache-Control':'private, no-store'}})
  if (token) result.cookies.set(guestCookie,token,{httpOnly:true,sameSite:'lax',secure:process.env.NODE_ENV==='production',
    path:'/',maxAge:3600*24*365})
  return result
},{maxBytes:1024})
