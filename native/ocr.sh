#!/bin/sh
# Reuse the legacy OCR runtime, verified against the package-lock integrity values.
# No npm installation or build scripts. Only the browser worker and models ship.
set -eu
cd "$(dirname "$0")"
out=dist/question-ocr
mkdir -p "$out"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
extract() {
  curl --fail --silent --show-error --location --retry 3 "$1" -o "$tmp/engine.tgz"
  test "$(openssl dgst -sha512 -binary "$tmp/engine.tgz" | openssl base64 -A)" = "$2"
  tar -xzf "$tmp/engine.tgz" -C "$tmp" "$3"
}
extract 'https://registry.npmjs.org/tesseract.js/-/tesseract.js-7.0.0.tgz' 'exPBkd+z+wM1BuMkx/Bjv43OeLBxhL5kKWsz/9JY+DXcXdiBjiAch0V49QR3oAJqCaL5qURE0vx9Eo+G5YE7mA==' 'package/dist'
cp "$tmp/package/dist/tesseract.min.js" "$out/tesseract.min.js"
cp "$tmp/package/dist/worker.min.js" "$out/worker.min.js"
cp "$tmp/package/dist/"*.LICENSE.txt "$out/"
extract 'https://registry.npmjs.org/tesseract.js-core/-/tesseract.js-core-7.0.0.tgz' 'WnNH518NzmbSq9zgTPeoF8c+xmilS8rFIl1YKbk/ptuuc7p6cLNELNuPAzcmsYw450ca6bLa8j3t0VAtq435Vw==' 'package'
cp "$tmp/package/LICENSE" "$out/LICENSE"
cp "$tmp/package/tesseract-core-lstm.wasm.js" "$out/tesseract-core-lstm.wasm.js"
cp "$tmp/package/tesseract-core-simd-lstm.wasm.js" "$out/tesseract-core-simd-lstm.wasm.js"
cp "$tmp/package/tesseract-core-relaxedsimd-lstm.wasm.js" "$out/tesseract-core-relaxedsimd-lstm.wasm.js"
extract 'https://registry.npmjs.org/@tesseract.js-data/eng/-/eng-1.0.0.tgz' 'mbTumm6KQPUHyzTPQaF3ObXYnx0SqqfV2nabqFVQBwD6Kl7PhGSLSzOlfFTWy0P3BjghaSKA2W9GB19Jk+ZcTg==' 'package/4.0.0_best_int'
cp "$tmp/package/4.0.0_best_int/eng.traineddata.gz" "$out/eng.traineddata.gz"
extract 'https://registry.npmjs.org/@tesseract.js-data/chi_sim/-/chi_sim-1.0.0.tgz' 'iuErURkPbECDUazgsLn/r3c+tU2y5o5S/w14d0A/YiagfsjYyZKgTo75RUpsGJ311qtu0dIX4hqnXAAjmqf2CA==' 'package/4.0.0_best_int'
cp "$tmp/package/4.0.0_best_int/chi_sim.traineddata.gz" "$out/chi_sim.traineddata.gz"
