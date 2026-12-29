#!/bin/sh
# Export only the Rust workspaces and their documented static inputs.
set -eu
dir=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
dest=${1:?usage: sh native/export.sh NEW_DIRECTORY}
mkdir "$dest"
dest=$(CDPATH='' cd -- "$dest" && pwd)
cd "$dir"
for path in \
    scripts/backup-key.ps1 \
    __tests__/fixtures/search-relevance-queries.json \
    native/src \
    native/assets \
    native/Cargo.toml \
    native/Cargo.lock \
    native/browser/src \
    native/browser/Cargo.toml \
    native/README.md \
    native/tests \
    native/sql \
    native/container.sh \
    native/Dockerfile \
    native/ocr.sh \
    native/build.sh \
    native/rust-toolchain.toml \
    native/export.sh \
    docs/data/neon-public-baseline.sql \
    supabase/migrations/05[789]_*.sql \
    supabase/migrations/06[0-9]_*.sql \
    supabase/migrations/07[01]_*.sql \
    rust/src \
    rust/rust-toolchain.toml \
    rust/Cargo.toml \
    rust/Cargo.lock \
    app/exams/catalog.json \
    app/exams/roles.json \
    app/exams/room.module.css \
    app/exams/studio.css \
    app/exams/training/training.css \
    app/exams/training/sample.json \
    features/notes/notes.module.css \
    features/notes/overview.module.css \
    features/questions/bank.module.css \
    shared/ui/focusTimer.module.css \
    features/desk/desk.module.css \
    public/training \
    public/cursor-effects \
    public/*-share.png \
    public/logo.png \
    public/exam-notes.svg \
    public/favicon.ico \
    public/favicon-32x32.png \
    public/apple-icon.png \
    public/manifest.json \
    public/study-window.webp \
    public/study-window-small.webp \
    features/notes/graph.module.css
do
    mkdir -p "$dest/$(dirname "$path")"
    cp -R "$path" "$dest/$path"
done
cd "$dest"
if find . \( -type l -o -name 'node_modules' -o -name 'package*.json' -o -name '.env*' -o -name '*.ts' -o -name '*.tsx' -o -name '*.mts' -o -name '*.cts' -o -name '*.js' -o -name '*.jsx' -o -name '*.mjs' -o -name '*.cjs' \) -print | grep .; then
    echo 'Unexpected files in source export' >&2
    exit 1
fi
cp native/README.md README.md
printf 'Rust source exported to %s\n' "$dest"
