import type { NextRequest } from 'next/server'
import { EditionEditConflict } from './learn/edit-conflict'
import { server } from './rust'
import { logFailure } from './security/log'

// Each route supplies its own static set of database functions. Neither route
// selection, session identity nor the list of capabilities comes from the body.
type Operations = Record<string, (...args: never[]) => Promise<unknown>>
type Http = { status: number; body: unknown; cache?: string; invalidate?: string[] }
type Call = [string, unknown[]]
type Plan = {
  calls: Call[]
  serial?: boolean
  resolve?: boolean
  cover?: string
  links?: unknown[]
  asset?: 'required' | 'optional'
  invalidate?: boolean
  quota?: 'interaction' | 'post-view' | 'newsletter' | 'gallery-like'
  key?: string
  context?: unknown
  passthrough?: boolean
  wrap?: string
  cache?: string
  attachWorkbook?: boolean
}
type Step = Http | Plan | { read: 'json' | 'optional-charge' | 'workbook'; quota?: 'comment' | 'submission' }
type Access = 'public' | 'optional' | 'account' | 'admin' | 'study'

function send({ status, body, cache }: Http) {
  return Response.json(body, { status, headers: cache ? { 'Cache-Control': cache } : undefined })
}

async function identity(access: Access) {
  if (access === 'study') {
    const { getAdminAccountId } = await import('./auth')
    return { actor: await getAdminAccountId() }
  }
  if (access === 'public') return {}
  if (access === 'admin') {
    const { requireAdminApi } = await import('./auth')
    return { admin: Boolean(await requireAdminApi()) }
  }
  const { currentIdentity } = await import('./rust-session')
  return currentIdentity()
}

async function execute(plan: Plan, operations: Operations) {
  // Reject missing bindings before issuing a write. A dependent read must run
  // after the write, while independent queries share the same network round trip.
  const tasks = plan.calls.map(([key, args]) => {
    if (!Object.hasOwn(operations, key) || typeof operations[key] !== 'function') {
      throw new Error('Unbound database operation')
    }
    return () => Reflect.apply(operations[key], undefined, args)
  })
  if (!plan.serial) return Promise.all(tasks.map(run => run()))
  const results: unknown[] = []
  for (const run of tasks) results.push(await run())
  return results
}

export function api(op: string, bind: () => Operations) {
  return async function handle(request?: NextRequest, params?: Record<string, string>): Promise<Response> {
    try {
      const search = request ? new URL(request.url).searchParams : new URLSearchParams()
      const query = Object.fromEntries(Array.from(search.keys(), key => [key, search.get(key)]))
      const access = server<Access>('api.access', { op, query })
      const actor = await identity(access)
      const input = { op, query, params, ...actor }
      let step = server<Step>('api.begin', input)
      let snapshot: unknown
      if ('read' in step) {
        if (!request) throw Error('Missing request')
        if (step.quota) {
          const { allowAuthAttempt } = await import('./auth-rate-limit')
          if (!await allowAuthAttempt(request, step.quota, String(actor.actor))) {
            return send({ status: 429, body: { error: '操作太频繁，请稍后重试' } })
          }
        }
        let body: unknown
        if (step.read === 'optional-charge') {
          const text = await request.text()
          try {
            body = text ? JSON.parse(text) : { requestId: crypto.randomUUID() }
          } catch {
            return send({ status: 400, body: { error: '请求格式无效' } })
          }
        } else if (step.read === 'workbook') {
          const { workbookStructure } = await import('@/features/research/lib/workbook')
          const original = await request.json()
          snapshot = original.snapshot
          body = { revision: original.revision, snapshot: workbookStructure(snapshot) }
        } else {
          try { body = await request.json() } catch {
            return send(server<Http>('api.failure', { op, invalidJson: true }))
          }
        }
        step = server<Http | Plan>('api.begin', { ...input, body })
      }
      if ('status' in step) return send(step)
      if (step.cover) {
        const { safePostImageUrl } = await import('./html/sanitize-post')
        if (!safePostImageUrl(step.cover)) return send({ status: 400, body: { error: '提交字段格式无效' } })
      }
      if (step.links) {
        const { safeLink } = await import('@/shared/markdown/sanitize')
        if (step.links.some(v => v != null && (typeof v !== 'string' || (v.trim() && !safeLink(v))))) {
          return send({ status: 400, body: { error: '项目链接地址无效' } })
        }
      }
      if (step.attachWorkbook) step.calls[0][1][1] = snapshot
      if (step.quota) {
        if (!request) throw Error('Missing request')
        const [{ allowAuthAttempt }, { clientIp }] = await Promise.all([import('./auth-rate-limit'), import('./rate-limit')])
        const key = step.key ?? (actor.actor ? String(actor.actor) : clientIp(request))
        if (!await allowAuthAttempt(request, step.quota, key)) {
          return send({ status: 429, body: { error: '操作太频繁，请稍后再试' } })
        }
      }
      const operations = bind()
      let values = await execute(step, operations)
      // A draft lookup requires a fresh database role before choosing the query.
      if (step.resolve) {
        step = server<Http | Plan>('api.finish', { op, values, context: step.context })
        if ('status' in step) return send(step)
        values = await execute(step, operations)
      }
      // Large collections whose response is already final don't cross Wasm again.
      if (step.wrap) return send({ status: 200, body: { [step.wrap]: values[0] }, cache: step.cache })
      if (step.passthrough) return Response.json(values[0])
      if (step.asset && values[0]) {
        try {
          const { deleteGitHubAsset } = await import('./github-assets')
          await deleteGitHubAsset(String(values[0]))
        } catch (err) {
          if (step.asset === 'required') throw err
          logFailure('rust-api/asset', err)
        }
      }
      const result = server<Http>('api.finish', { op, values, context: step.context })
      const reply = send(result)
      if (step.invalidate || result.invalidate) {
        const { invalidatePublishedContent } = await import('./content-cache')
        const slugs = result.invalidate ?? []
        const status = slugs.length || step.invalidate ? invalidatePublishedContent(slugs) : 'unchanged'
        reply.headers.set('X-Content-Cache-Status', status)
      }
      return reply
    } catch (err) {
      const failure = server<Http>('api.failure', {
        op, cause: err instanceof Error ? err.message : '',
        code: (err as { code?: unknown } | null)?.code, editionConflict: err instanceof EditionEditConflict,
      })
      if (failure.status >= 500) logFailure('rust-api/' + op, err)
      return send(failure)
    }
  }
}
