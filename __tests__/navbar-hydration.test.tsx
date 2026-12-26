import React, { act } from 'react'
import { renderToString } from 'react-dom/server'
import { hydrateRoot } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'
import Navbar from '@/components/layout/Navbar'

const navigation = vi.hoisted(() => ({ pathname: '/skills', role: '' }))
vi.mock('next/navigation', () => ({ usePathname: () => navigation.pathname, useRouter: () => ({ push: vi.fn() }) }))
vi.mock('next-auth/react', () => ({ useSession: () => ({ data: navigation.role ? { user: { id: "2", role: navigation.role } } : null }), signOut: vi.fn() }))
vi.mock('next/link', () => ({ useLinkStatus: () => ({ pending: false }), default: ({ children, prefetch, ...props }: React.ComponentProps<'a'> & { prefetch?: boolean }) => <a {...props} data-prefetch={String(prefetch)}>{children}</a> }))
vi.mock('next/image', () => ({ default: (props: React.ComponentProps<'img'>) => React.createElement('img', props) }))
vi.mock('@/components/layout/UserMenu', () => ({ default: () => null }))
vi.mock('@/components/layout/NotificationBell', () => ({ default: () => null }))

afterEach(() => { navigation.role = ''; vi.unstubAllGlobals(); vi.restoreAllMocks(); document.body.innerHTML = '' })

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
  navigation.pathname = '/blog/daily-learn-2026-10-09'
  let root: ReturnType<typeof hydrateRoot> | undefined
  try {
    await act(async () => { root = hydrateRoot(host, <Navbar />, { onRecoverableError: error => errors.push(error) }) })
    expect(host.querySelector('nav a[href="/blog"] span')).not.toBeNull()
    expect(host.querySelector('nav a[href="/skills"] span')).toBeNull()
    expect(host.querySelector('nav a[href="/skills"]')).toHaveAttribute('data-prefetch', 'false')
    expect(host.querySelector('nav a[href="/login"]')).toHaveAttribute('data-prefetch', 'false')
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
        expect(links[0]).toHaveAttribute('data-prefetch', 'false')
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
