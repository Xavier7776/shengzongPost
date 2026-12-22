import { NextResponse } from 'next/server'
import { withWriteGuard } from '@/lib/security/write-guard'
import { allowAuthAttempt } from '@/lib/auth-rate-limit'
import { noteOwner, newVisitor, guestCookie, registerAccount, aiEnabled } from '@/lib/db/note-space'
import { listNotes, loadNote } from '@/lib/db/study-notes'
import { inbox } from '@/lib/db/study-captures'

export const POST = withWriteGuard(async request=>{
  let owner = await noteOwner(request)
  let token = ''
  if (!owner) {
    if (!await allowAuthAttempt(request,'note-guest','visitors')) return NextResponse.json({error:'访客访问频繁，请稍后重试。'},{status:429})
    const visitor = await newVisitor()
    token = visitor.token
    owner = visitor.owner
  } else if (owner>0) await registerAccount(owner)
  const [entries,pending] = await Promise.all([listNotes(owner),inbox(owner)])
  const initial = entries.length ? await loadNote(owner,entries[0].id) : null
  const result = NextResponse.json({owner,entries,pending,initial,
    aiAvailable:aiEnabled(owner) && Boolean(process.env.OPENCODE_GO_API_KEY?.trim())},
    {headers:{'Cache-Control':'private, no-store'}})
  if (token) result.cookies.set(guestCookie,token,{httpOnly:true,sameSite:'lax',secure:process.env.NODE_ENV==='production',
    path:'/',maxAge:3600*24*365})
  return result
},{maxBytes:1024})
