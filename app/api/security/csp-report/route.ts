import { server } from '@/lib/rust'
import { NextRequest } from 'next/server'
import { rateLimit, clientIp } from '@/lib/rate-limit'
import { withWriteGuard } from '@/lib/security/write-guard'

async function handlePOST(req: NextRequest) {
  if (!rateLimit('csp:'+clientIp(req),10,60_000)) return new Response(null,{status:204})
  let input: unknown
  let reports: { directive: string; scheme: string }[]
  try {
    input = JSON.parse(await req.text())
    reports = server('site.reports', input)
  } catch { return new Response(null, { status: 204 }) }
  for (const report of reports) console.info('[csp report-only]', report)
  return new Response(null,{status:204,headers:{'Cache-Control':'no-store'}})
}
export const POST = withWriteGuard(handlePOST,{maxBytes:32*1024})
