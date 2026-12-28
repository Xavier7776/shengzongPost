'use client'

import { useSession } from 'next-auth/react'
import { useEffect } from 'react'
import { activateDesk } from './cache'

export default function DeskSession() {
  const { data, status } = useSession()
  const user = data?.user as { id?: string; role?: string } | undefined
  const owner = user?.role === 'admin' ? Number(user.id) : null
  useEffect(() => {
    if (status === 'loading') return
    void activateDesk(owner)
  }, [status, owner])
  return null
}
