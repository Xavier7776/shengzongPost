import binary from '@/rust/pkg/panels.json'
import { createRuntime } from './runtime'

// Keep the catalog, gallery and inbox code off the home and study entry paths.
export const panels = createRuntime(binary.wasm)
