import { server } from '@/lib/rust'

export function isRasterImage(bytes: Uint8Array): boolean {
  return Boolean(server<string>('asset.format', Array.from(bytes.subarray(0, 12))))
}
