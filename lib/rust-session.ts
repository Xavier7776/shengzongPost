import { getServerSession } from 'next-auth'
import { authOptions } from './authOptions'

// Share the module only. Session reads must stay inside the individual request.
export async function currentActor() {
  const session = await getServerSession(authOptions)
  if (!session?.user) return null
  const id = Number((session.user as { id?: string }).id)
  return Number.isSafeInteger(id) && id > 0 ? id : 0
}
