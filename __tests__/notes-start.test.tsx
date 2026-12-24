import { cleanup,render,screen } from '@testing-library/react'
import { afterEach,expect,it,vi } from 'vitest'
import Workspace from '@/features/notes/NotesWorkspace'

vi.mock('@/features/notes/Notes',()=>({
  default:({owner}:{owner:number})=><h1>空间 {owner}</h1>,
}))

afterEach(()=>{
  cleanup()
  history.replaceState(null,'','/')
  vi.unstubAllGlobals()
})

it('consumes a direct navigation session exactly once without a second POST',async()=>{
  const fetch=vi.fn()
  vi.stubGlobal('fetch',fetch)
  const pending=Promise.resolve(Response.json({owner:42}))
  render(<Workspace startHome pending={pending}/>)
  expect(await screen.findByRole('heading')).toHaveTextContent('空间 42')
  expect(fetch).not.toHaveBeenCalled()
})

it('shows the server error instead of opening a second space after a rejected session',async()=>{
  const fetch=vi.fn()
  vi.stubGlobal('fetch',fetch)
  render(<Workspace startHome pending={Promise.resolve(Response.json({error:'访问频繁'},{status:429}))}/>)
  expect(await screen.findByText('访问频繁')).toBeVisible()
  expect(fetch).not.toHaveBeenCalled()
})

it.each([
  ['/notes','/session?home=1'],
  ['/notes?view=library','/session'],
])('recovers from a failed early fetch on %s',async(path,endpoint)=>{
  history.replaceState(null,'',path)
  const fetch=vi.fn().mockResolvedValue(Response.json({owner:12}))
  vi.stubGlobal('fetch',fetch)
  render(<Workspace startHome pending={Promise.resolve(null)}/>)
  expect(await screen.findByRole('heading')).toHaveTextContent('空间 12')
  expect(fetch).toHaveBeenCalledExactlyOnceWith('/api/admin/notes'+endpoint,
    expect.objectContaining({method:'POST',cache:'no-store'}))
})
