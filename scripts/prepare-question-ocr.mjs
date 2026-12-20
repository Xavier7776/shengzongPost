import { mkdirSync, copyFileSync } from 'node:fs'
import { join } from 'node:path'

// Keep the worker, Wasm and fast language models same-origin, outside the main JS bundle.
const out = 'public/question-ocr'
mkdirSync(out, { recursive: true })
function copy(source, name) {
  copyFileSync(join('node_modules', source), join(out, name))
}
copy('tesseract.js/dist/worker.min.js', 'worker.min.js')
copy('tesseract.js-core/LICENSE', 'LICENSE.txt')
for (const variant of ['', 'simd-', 'relaxedsimd-']) {
  const name = 'tesseract-core-' + variant + 'lstm.wasm.js'
  copy('tesseract.js-core/' + name, name)
}
for (const lang of ['chi_sim', 'eng']) {
  const name = lang + '.traineddata.gz'
  copy('@tesseract.js-data/' + lang + '/4.0.0_best_int/' + name, name)
}
