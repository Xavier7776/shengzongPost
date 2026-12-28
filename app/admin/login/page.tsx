import { ServerView } from '@/lib/ServerView'
import { server } from '@/lib/rust'
import { AdminLogin, DevBypass } from './AdminLogin'

export default async function LoginPage({ searchParams }: {
  searchParams: Promise<{ from?: string | string[] }>
}) {
  const { from } = await searchParams
  const entry = server<{ title: string; description: string; callbackUrl: string }>('admin.entry', from)
  const dev = process.env.NODE_ENV === 'development'
  return <ServerView view="ui.login" state={{ ...entry, dev }}
    slots={{ signIn: <AdminLogin callbackUrl={entry.callbackUrl} />, bypass: dev && <DevBypass /> }} />
}
