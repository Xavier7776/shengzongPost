import { randomUUID } from 'node:crypto'
import type { NextRequest } from 'next/server'
import type { AssetUploadOptions } from './github-assets'
import { server } from './rust'
import { uploadLarge } from './uploadLarge'
import { logFailure } from './security/log'

type Target = 'markdown' | 'avatar' | 'submission' | 'gallery' | 'cursor' | 'project' | 'slide' | 'post'
type Policy = { role: 'admin' | 'account'; denied: string; failure: string }
type Plan = { error: string } | { options: AssetUploadOptions; tags?: string[]; filename?: string }

const error = (message: string, status = 400) => Response.json({ error: message }, { status })

// The route fixes the destination. Only a verified session supplies the actor.
// No multipart fields are read until authentication and quota checks succeed.
export function upload(target: Target) {
  return async function handle(request: NextRequest) {
    const policy = server<Policy>('asset.policy', { target })
    try {
      let actor: number | undefined
      if (policy.role === 'account') {
        const { currentIdentity } = await import('./rust-session')
        const { actor: id } = await currentIdentity()
        if (id === null) return error(policy.denied, 401)
        if (!id) return error('用户信息异常')
        const { allowAuthAttempt } = await import('./auth-rate-limit')
        if (!await allowAuthAttempt(request, 'upload', String(id))) return error('操作太频繁，请稍后重试', 429)
        actor = id
      } else {
        const { requireAdminApi } = await import('./auth')
        const session = await requireAdminApi()
        if (!session) return error(policy.denied, 401)
        if (target === 'post') {
          const { getAdminUserId } = await import('./db')
          actor = Number((session.user as { id?: string }).id ?? await getAdminUserId())
          if (!Number.isSafeInteger(actor) || actor <= 0) return error('管理员账号不可用', 403)
        }
      }
      const form = await request.formData()
      const field = (name: string) => {
        const item = form.get(name)
        return typeof item === 'string' ? item : ''
      }
      const file = form.get('file')
      const image = file && typeof file !== 'string' ? file : undefined
      const plan = server<Plan>('asset.upload', {
        target, actor, key: field('key'), tags: field('tags'), name: image?.name,
        mime: image?.type, size: image?.size, nonce: randomUUID(),
        signature: image ? Array.from(new Uint8Array(await image.slice(0, 12).arrayBuffer())) : [],
      })
      if ('error' in plan) return error(plan.error)
      if (!image) return error('请选择文件')
      const result = await uploadLarge(Buffer.from(await image.arrayBuffer()), plan.options)
      const { secure_url: url, public_id } = result
      switch (target) {
        case 'avatar': {
          const { sql } = await import('./db')
          await sql`UPDATE users SET avatar=${url} WHERE id=${actor}`
          return Response.json({ url })
        }
        case 'gallery': {
          const { createGalleryImage } = await import('./db')
          const saved = await createGalleryImage({
            url, public_id, title: field('title'), category: field('category'), description: field('description'),
            tags: plan.tags ?? [], width: result.width, height: result.height,
          })
          return Response.json({ success: true, image: saved })
        }
        case 'post': {
          if (!actor) throw new Error('Missing administrator')
          const { createPostImage } = await import('./db')
          const saved = await createPostImage({
            post_slug: field('postSlug') || null, url, public_id, filename: image.name,
            size: image.size, mime_type: image.type, uploaded_by: actor,
          })
          return Response.json({ url: saved.url, id: saved.id, public_id: saved.public_id })
        }
        case 'markdown': return Response.json({ url, filename: image.name, size: image.size })
        case 'cursor': return Response.json({ success: true, url, filename: plan.filename })
        case 'project': return Response.json({ ok: true, url, public_id })
        default: return Response.json({ ok: true, url })
      }
    } catch (cause) {
      logFailure('upload/' + target, cause)
      return error(policy.failure, 500)
    }
  }
}
