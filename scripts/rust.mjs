import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync, writeFileSync, mkdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { resolve } from 'node:path'
import { homedir } from 'node:os'

const cwd = fileURLToPath(new URL('../rust/', import.meta.url))
const check = process.argv.includes('--check')
const features = ['web', 'panels', 'server', 'planner']
if (!check && process.argv.includes('--ensure') &&
    features.every(feature => existsSync(resolve(cwd, 'pkg', feature + '.json')))) {
  process.exit(0)
}
// Keep local usernames and machine paths out of the compiled modules.
process.env.CARGO_ENCODED_RUSTFLAGS = [
  '--remap-path-prefix=' + resolve(process.env.CARGO_HOME || homedir() + '/.cargo') + '=/cargo',
  '--remap-path-prefix=' + resolve(cwd) + '=/mindstack',
].join('\x1f')
const cargo = (...args) => execFileSync('cargo', args, { cwd, stdio: 'inherit' })
cargo('fmt', '--check')
cargo('test', '--locked', '--all-features')
mkdirSync(resolve(cwd, 'pkg'), { recursive: true })
for (const feature of features) {
  cargo('build', '--locked', '--target', 'wasm32-unknown-unknown', '--release', '--features', feature)
  const bytes = readFileSync(resolve(cwd, process.env.CARGO_TARGET_DIR || 'target', 'wasm32-unknown-unknown/release/mindstack.wasm'))
  const module = new WebAssembly.Module(bytes)
  if (WebAssembly.Module.imports(module).length) throw Error('Unexpected host imports')
  const file = resolve(cwd, 'pkg', feature + '.json')
  const content = JSON.stringify({ wasm: bytes.toString('base64') }) + '\n'
  if (!check) writeFileSync(file, content)
  else if (readFileSync(file, 'utf8').replaceAll('\r\n', '\n') !== content) throw Error('Rebuild ' + feature + ' with npm run rust:build')
  console.log(feature, bytes.length, 'bytes')
}
