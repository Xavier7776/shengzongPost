import AdminLogin from './AdminLogin'

export default async function LoginPage({ searchParams }: {
  searchParams: Promise<{ from?: string | string[] }>
}) {
  const { from } = await searchParams
  return <AdminLogin notes={from === 'notes'} study={from === 'study'} questions={from === 'questions'} experiments={from === 'experiments'} />
}
