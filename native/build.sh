#!/bin/sh
set -eu
cd "$(dirname "$0")"
cargo build --locked --release --target wasm32-unknown-unknown -p mindstack-browser
mkdir -p dist
sh ocr.sh
cp assets/*.css dist/
cp ../features/desk/desk.module.css dist/desk.css
wasm-bindgen --target web --no-typescript --out-name site --out-dir dist \
  "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/mindstack_browser.wasm"
# Only the generated WebAssembly loader runs as a browser module.
printf '\nawait __wbg_init();\n' >>dist/site.js
# The larger calculation engine is only loaded by the research workspace.
cargo build --locked --release --target wasm32-unknown-unknown -p mindstack-browser --features spreadsheet
wasm-bindgen --target web --no-typescript --out-name research --out-dir dist \
  "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/mindstack_browser.wasm"
printf '\nawait __wbg_init();\n' >>dist/research.js
cargo build --locked --release -p mindstack-site
