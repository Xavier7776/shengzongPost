import { createRuntime } from './runtime'
import binary from '@/rust/pkg/planner.json'

export const planner = createRuntime(binary.wasm)
