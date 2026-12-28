import { getServerSession } from 'next-auth'
import { createAuthOptions } from '@/lib/authOptions'
import { validId } from '@/features/questions/model'
import { loadDeskHome, loadDeskNote } from '@/lib/db/desk-home'
import { loadQuestionBank } from '@/lib/db/private-questions'
import { withWriteGuard } from '@/lib/security/write-guard'
import { manifest } from '@/features/desk/delta'

const headers = { 'Cache-Control': 'private, no-store' }

export const POST = withWriteGuard(async request => {
  const { owner, view, known, revision, note } = await request.json()
  if (view !== 'home' && view !== 'bank' && !(view === 'note' && validId(note))) return Response.json({}, { status: 400, headers })

  let data: unknown
  let failed = false
  const session = await getServerSession(createAuthOptions(async id => {
    if (owner !== id) return null
    const versions = manifest(known)
    const version = Number.isSafeInteger(revision) && revision > 0 && revision <= 2147483647 ? revision : 0
    try {
      if (view === 'bank') {
        const bank = await loadQuestionBank(id, versions)
        if (!bank || bank.account.id !== id) return null
        data = { order: bank.order, changes: bank.items }
        return bank.account
      }
      if (view === 'note') {
        const result = await loadDeskNote(id, note, version)
        if (!result || result.account.id !== id) return null
        data = result.data
        return result.account
      }
      const home = await loadDeskHome(id, versions, version)
      if (!home || home.account.id !== id) return null
      data = home.data
      return home.account
    } catch (error) {
      failed = true
      throw error
    }
  }))
  if (failed) return Response.json({ error: '暂时无法读取工作台。' }, { status: 503, headers })
  const user = session?.user as { id?: string; role?: string } | undefined
  if (user?.role !== 'admin' || !data) return Response.json({}, { status: 401, headers })
  return Response.json({ owner: Number(user.id), data }, { headers })
}, { maxBytes: 1024 * 1024 })
