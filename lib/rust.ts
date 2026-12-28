import binary from '@/rust/pkg/server.json'
import { createRuntime } from '@/shared/rust/runtime'

export const server = createRuntime(binary.wasm)

export function manifest(known: unknown) {
  return server<Record<string, number>>('desk.manifest', known)
}
