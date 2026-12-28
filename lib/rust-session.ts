import { getServerSession } from 'next-auth'
import { authOptions } from './authOptions'

// Share the module only. Session reads must stay inside the individual request.
export async function currentIdentity() {
  const session = await getServerSession(authOptions)
  if (!session?.user) return { actor: null }
  const id = Number((session.user as { id?: string }).id)
  return {
    actor: Number.isSafeInteger(id) && id > 0 ? id : 0,
    name: session.user.name,
    role: (session.user as { role?: string }).role,
  }
}
