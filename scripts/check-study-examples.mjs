// Compile the exact sources offered in the study workspace. No network or model needed.
import { readFileSync, writeFileSync, mkdtempSync, rmSync } from 'node:fs'
import { execFileSync } from 'node:child_process'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import assert from 'node:assert/strict'

const units = Object.values(JSON.parse(readFileSync(new URL('../native/assets/article-quizzes.json', import.meta.url), 'utf8')))
const cwd = mkdtempSync(join(tmpdir(), 'study-examples-'))
try {
  const files = new Set()
  for (const { filename, code } of units) {
    assert.match(filename, /^[A-Z][a-zA-Z0-9]+\.java$/)
    assert(!files.has(filename), filename)
    files.add(filename)
    writeFileSync(join(cwd, filename), code + '\n')
  }
  execFileSync('javac', ['-encoding', 'UTF-8', '--release', '17', ...files], { cwd })
  for (const { filename, output } of units) {
    const result = execFileSync('java', ['-Dfile.encoding=UTF-8', '-Dstdout.encoding=UTF-8', filename.slice(0, -5)],
      { cwd, encoding: 'utf8', timeout: 10000 })
    assert.equal(result.trimEnd().replaceAll('\r\n', '\n'), output, filename)
  }
  console.log(files.size + ' Java examples compiled and matched their expected output')
} finally {
  rmSync(cwd, { recursive: true, force: true })
}
