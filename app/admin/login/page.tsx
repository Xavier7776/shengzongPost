import AdminLogin from './AdminLogin'

export default async function LoginPage({ searchParams }: {
  searchParams: Promise<{ from?: string | string[] }>
}) {
  const { from } = await searchParams
  return <AdminLogin study={from === 'study'} questions={from === 'questions'} experiments={from === 'experiments'} />
}
