import React, { act } from 'react'
import { fireEvent, render } from '@testing-library/react'
import { renderToString } from 'react-dom/server'
import { hydrateRoot } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'
import Navbar from '@/components/layout/Navbar'
import IntentLink from '@/components/ui/IntentLink'

const navigation = vi.hoisted(() => ({ pathname: '/skills', role: '' }))
vi.mock('next/navigation', () => ({ usePathname: () => navigation.pathname, useRouter: () => ({ push: vi.fn() }) }))
vi.mock('next-auth/react', () => ({ useSession: () => ({ data: navigation.role ? { user: { id: "2", role: navigation.role } } : null }), signOut: vi.fn() }))
vi.mock('next/link', () => ({ useLinkStatus: () => ({ pending: false }), default: ({ children, prefetch, ...props }: React.ComponentProps<'a'> & { prefetch?: boolean }) => <a {...props} data-prefetch={String(prefetch)}>{children}</a> }))
vi.mock('next/image', () => ({ default: (props: React.ComponentProps<'img'>) => React.createElement('img', props) }))
vi.mock('@/components/layout/UserMenu', () => ({ default: () => null }))
vi.mock('@/components/layout/NotificationBell', () => ({ default: () => null }))

afterEach(() => { navigation.role = ''; vi.unstubAllGlobals(); vi.restoreAllMocks(); document.body.innerHTML = '' })

it('prepares public destinations without hover and keeps private data out of full prefetches', () => {
  const { getByText } = render(<>
    <IntentLink href="/blog">博客</IntentLink>
    <IntentLink href="/skills">热门</IntentLink>
    <IntentLink href="/study">学习</IntentLink>
    <IntentLink href="/profile">个人设置</IntentLink>
  </>)
  expect(getByText('博客')).toHaveAttribute('data-prefetch', 'true')
  expect(getByText('热门')).toHaveAttribute('data-prefetch', 'true')
  expect(getByText('学习')).toHaveAttribute('data-prefetch', 'true')
  expect(getByText('个人设置')).toHaveAttribute('data-prefetch', 'null')
})

it.each([{saveData: true}, {effectiveType: '2g'}, {effectiveType: 'slow-2g'}])('waits for intent on limited connections %o', connection => {
  vi.stubGlobal('navigator', { connection, onLine: true })
  const { getByText } = render(<>
    <IntentLink href="/blog">博客</IntentLink>
    <IntentLink href="/study">学习</IntentLink>
  </>)
  const blog = getByText('博客')
  const study = getByText('学习')
  expect(blog).toHaveAttribute('data-prefetch', 'false')
  fireEvent.pointerEnter(blog)
  expect(blog).toHaveAttribute('data-prefetch', 'true')
  expect(study).toHaveAttribute('data-prefetch', 'false')
  fireEvent.pointerLeave(blog)
  expect(blog).toHaveAttribute('data-prefetch', 'false')
  fireEvent.focus(study)
  expect(study).toHaveAttribute('data-prefetch', 'true')
  fireEvent.blur(study)
  expect(study).toHaveAttribute('data-prefetch', 'false')
})

it('closes the mobile modal on the navigation click without waiting for exit animations', () => {
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: vi.fn(), removeEventListener: vi.fn() }))
  vi.stubGlobal('requestAnimationFrame', () => 0)
  vi.stubGlobal('cancelAnimationFrame', vi.fn())
  const { container } = render(<Navbar />)
  const drawer = container.querySelector('dialog')!
  drawer.setAttribute('open', '')
  drawer.close = vi.fn()
  const blog = drawer.querySelector('a[href="/blog"]')!
  blog.addEventListener('click', event => event.preventDefault())
  fireEvent.click(blog)
  expect(drawer.close).toHaveBeenCalledOnce()
})

it('hydrates route-dependent active links consistently and then tracks the browser route', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true)
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: vi.fn(), removeEventListener: vi.fn() }))
  vi.stubGlobal('requestAnimationFrame', (callback: FrameRequestCallback) => { callback(0); return 0 })
  const errors: unknown[] = []
  const consoleError = vi.spyOn(console, 'error').mockImplementation((...args) => errors.push(args))
  navigation.pathname = '/skills'
  const host = document.createElement('div')
  host.innerHTML = renderToString(<Navbar />)
  document.body.append(host)
  expect(host.querySelector('nav a[href="/skills"] span')).toBeNull()
  expect(host.querySelector('nav a[href="/skills"]')).toHaveAttribute('data-prefetch', 'false')
  navigation.pathname = '/blog/daily-learn-2026-10-09'
  let root: ReturnType<typeof hydrateRoot> | undefined
  try {
    await act(async () => { root = hydrateRoot(host, <Navbar />, { onRecoverableError: error => errors.push(error) }) })
    expect(host.querySelector('nav a[href="/blog"] span')).not.toBeNull()
    expect(host.querySelector('nav a[href="/skills"] span')).toBeNull()
    expect(host.querySelector('nav a[href="/skills"]')).toHaveAttribute('data-prefetch', 'true')
    expect(host.querySelector('nav a[href="/login"]')).toHaveAttribute('data-prefetch', 'true')
    navigation.pathname = '/skills'
    await act(async () => { root?.render(<Navbar />) })
    expect(host.querySelector('nav a[href="/skills"] span')).not.toBeNull()
    expect(host.querySelector('nav a[href="/blog"] span')).toBeNull()
    for (const role of ['', 'user', 'admin', 'user']) {
      navigation.role = role
      navigation.pathname = '/study/questions'
      await act(async () => { root?.render(<Navbar />) })
      expect(host.querySelector('a[href="/learn"]')).toBeNull()
      expect(host.querySelectorAll('a[href="/study/questions"]')).toHaveLength(0)
      expect(host.querySelectorAll('a[href="/study"]')).toHaveLength(role === 'admin' ? 2 : 0)
      expect(host.querySelectorAll('a[href="/notes"]')).toHaveLength(role === 'admin' ? 0 : 2)
      if (role !== 'admin') continue
      for (const selector of ['nav', 'dialog']) {
        const links = host.querySelectorAll(selector + ' [aria-current="page"]')
        expect(links).toHaveLength(1)
        expect(links[0]).toHaveTextContent('学习')
        expect(links[0]).toHaveAttribute('href', '/study')
        expect(links[0]).toHaveAttribute('data-prefetch', 'true')
      }
      navigation.pathname = '/study'
      await act(async () => { root?.render(<Navbar />) })
      expect(host.querySelector('nav [aria-current="page"]')).toHaveTextContent('学习')
    }
    expect(errors).toEqual([])
  } finally {
    await act(async () => root?.unmount())
    consoleError.mockRestore()
  }
})
