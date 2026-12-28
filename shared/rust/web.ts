import binary from '@/rust/pkg/web.json'
import { createRuntime } from './runtime'

export const web = createRuntime(binary.wasm)
