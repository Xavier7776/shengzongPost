'use client'

import { signIn } from 'next-auth/react'
import { Github, Zap } from 'lucide-react'
import { useRouter } from 'next/navigation'

export function AdminLogin({ callbackUrl }: { callbackUrl: string }) {
  return <button
    onClick={() => signIn('github', { callbackUrl })}
    className="w-full flex items-center justify-center gap-3 bg-gray-900 hover:bg-blue-600 text-white font-bold py-3.5 rounded-2xl transition-all duration-300 active:scale-95"
  >
    <Github className="w-5 h-5" />
    GitHub 登录
  </button>
}

export function DevBypass() {
  const router = useRouter()
  if (process.env.NODE_ENV !== 'development') return null
  async function handleDevBypass() {
    await fetch('/api/auth/dev-bypass', { method: 'POST' })
    router.push('/admin')
    router.refresh()
  }
  return <button
    onClick={handleDevBypass}
    className="w-full flex items-center justify-center gap-3 bg-amber-50 hover:bg-amber-100 border border-amber-200 text-amber-700 font-bold py-3.5 rounded-2xl transition-all duration-300 active:scale-95 text-sm"
  >
    <Zap className="w-4 h-4" />
    跳过登录（仅开发环境）
  </button>
}
