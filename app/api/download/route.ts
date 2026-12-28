import { server } from '@/lib/rust'
import { logFailure } from '@/lib/security/log'
import { allowedAssetUrl } from '@/lib/security/remote-assets'
// Only pinned GitHub assets from this repository and allowlisted historical assets.
import { NextRequest } from 'next/server'

export const runtime = 'nodejs'
const MAX_DOWNLOAD_BYTES = 64 * 1024 * 1024
const DOWNLOAD_TIMEOUT_MS = 60_000


/** Limit downloaded bytes even when the upstream omits Content-Length. */
function boundedBody(body: ReadableStream<Uint8Array>): ReadableStream<Uint8Array> {
  const reader = body.getReader()
  let received = 0
  return new ReadableStream<Uint8Array>({
    async pull(controller) {
      try {
        const { done, value } = await reader.read()
        if (done) { controller.close(); return }
        received += value.byteLength
        if (received > MAX_DOWNLOAD_BYTES) {
          await reader.cancel('download exceeds configured limit')
          controller.error(new Error('download exceeds configured limit'))
          return
        }
        controller.enqueue(value)
      } catch (error) { controller.error(error) }
    },
    async cancel(reason) { await reader.cancel(reason) },
  })
}

export async function GET(req: NextRequest) {
  const raw = req.nextUrl.searchParams.get('url')
  const target = raw ? allowedAssetUrl(raw) : null
  const plan = server<{ status: number; error: string } | { filename: string; mime: string }>('site.download', {
    missing: !raw, trusted: Boolean(target), filename: req.nextUrl.searchParams.get('filename'),
  })
  if ('error' in plan) return Response.json({ error: plan.error }, { status: plan.status })
  if (!target) return new Response(null, { status: 403 })
  const { filename, mime } = plan

  try {
    // redirect:manual is deliberate: never follow a trusted host to an unchecked host/IP.
    const upstream = await fetch(target.href, {
      redirect: 'manual',
      signal: AbortSignal.timeout(DOWNLOAD_TIMEOUT_MS),
      headers: { 'Accept': 'application/octet-stream,*/*;q=0.8' },
    })
    if (!upstream.ok || !upstream.body) {
      return Response.json({ error: '附件获取失败或重定向被拒绝' }, { status: 502 })
    }
    const size = Number(upstream.headers.get('content-length'))
    if (Number.isFinite(size) && size > MAX_DOWNLOAD_BYTES) {
      await upstream.body.cancel()
      return Response.json({ error: '文件不能超过 64MB' }, { status: 413 })
    }
    return new Response(boundedBody(upstream.body), {
      status: 200,
      headers: {
        'Content-Type': mime,
        'Content-Disposition': 'attachment; filename*=UTF-8' + String.fromCharCode(39,39) + encodeURIComponent(filename),
        'Cache-Control': 'private, max-age=3600',
        'X-Content-Type-Options': 'nosniff',
      },
    })
  } catch (error) {
    logFailure('app/api/download', error)
    return Response.json({ error: '下载失败' }, { status: 502 })
  }
}
