import { createHash } from 'node:crypto'
import sharp from 'sharp'
import { maxImageChars } from '@/features/questions/model'

// Hash decoded pixels, not a filename, compressed bytes or a visually approximate thumbnail.
// Two different code lines must not collide just because their layouts are similar.
export async function fingerprint(data: unknown) {
  if (typeof data !== 'string' || data.length > maxImageChars || !/^data:image\/(png|jpeg|webp);base64,[A-Za-z0-9+/]+={0,2}$/.test(data)) return null
  try {
    const image = sharp(Buffer.from(data.split(',')[1], 'base64'), { limitInputPixels: 16000000 })
    const meta = await image.metadata()
    if (!data.startsWith('data:image/' + meta.format + ';') || (meta.pages ?? 1) !== 1) return null
    const pixels = await image.rotate().toColourspace('srgb').ensureAlpha().raw().toBuffer({ resolveWithObject: true })
    return createHash('sha256').update(pixels.info.width + 'x' + pixels.info.height + ':').update(pixels.data).digest('hex')
  } catch { return null }
}
