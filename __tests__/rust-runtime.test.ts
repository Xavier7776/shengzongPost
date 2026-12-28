// @vitest-environment node
import { expect, it } from 'vitest'
import browser from '@/rust/pkg/web.json'
import backend from '@/rust/pkg/server.json'
import planner from '@/rust/pkg/planner.json'
import { createRuntime } from '@/shared/rust/runtime'

it.each([browser, backend, planner])('loads a self-contained Rust module (#%#)', ({ wasm }) => {
  const compiled = new WebAssembly.Module(new Uint8Array(Buffer.from(wasm, 'base64')))
  expect(WebAssembly.Module.imports(compiled)).toEqual([])
  expect(WebAssembly.Module.exports(compiled).map(e => e.name)).toEqual(expect.arrayContaining(['input', 'run', 'memory']))
})

it('restricts each build to its commands and recovers after rejected requests', () => {
  const web = createRuntime(browser.wasm)
  const server = createRuntime(backend.wasm)
  expect(() => web('desk.sync', {})).toThrow('未知的操作')
  expect(() => server('ui.nav', {})).toThrow('未知的操作')
  expect(() => web('search.parse', { q: '🌊'.repeat(61) })).toThrow('120')
  const query = { q: '  知屿🌊 ', limit: '2' }
  expect(web('search.parse', query)).toEqual(server('search.parse', query))
  expect(web('search.parse', query)).toMatchObject({ q: '知屿🌊', pageSize: 2 })
})

it('keeps responses intact across memory growth and subsequent smaller requests', () => {
  const web = createRuntime(browser.wasm)
  const first = web('search.history', { items: ['博客'] })
  const large = Array.from({ length: 5000 }, () => '笔记'.repeat(50))
  expect(web('search.history', { items: large })).toEqual(large.slice(0, 10))
  expect(web('search.history', { items: ['☃'] })).toEqual(['☃'])
  expect(first).toEqual(['博客'])
})
