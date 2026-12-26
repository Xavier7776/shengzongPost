import { build } from 'vite'
import { resolve } from 'node:path'
import { writeFile } from 'node:fs/promises'
import { startup } from '../features/notes/startup.mjs'

// Direct visits need no blog layout, router runtime, fonts or hydration.
// Keep feature code shared with the Next entry used for in-site navigation.
const outDir = resolve('public/notes-app')
const { output } = await build({
  configFile: false,
  publicDir: false,
  base: '/notes-app/',
  resolve: { alias: { '@': resolve('.') } },
  build: {
    outDir, emptyOutDir: true, reportCompressedSize: false,
    rolldownOptions: {
      input: 'features/notes/standalone.tsx',
      onwarn(warning, warn) {
        if (warning.code !== 'MODULE_LEVEL_DIRECTIVE') warn(warning)
      },
      output: {
        codeSplitting: {
          groups: [{ name: 'home', test: /standalone\.tsx$/, includeDependenciesRecursively: true }],
        },
      },
    },
  },
  logLevel: 'warn',
})
const entry = output.find(asset => asset.type === 'chunk' && asset.isEntry)
if (!entry || entry.imports.length > 1) throw new Error('Unexpected notes entry dependencies')
const preload = entry.imports.map(name => '<link rel="modulepreload" href="/notes-app/' + name + '">').join('')
const css = Array.from(entry.viteMetadata.importedCss, name => output.find(asset => asset.fileName === name).source).join('\n')
if (!css || /<\/style/i.test(css)) throw new Error('Invalid notes stylesheet')

// Only static, build-time content goes into the HTML. Start the private POST
// before parsing styles and fetch the runtime in parallel with the application.
await writeFile(resolve(outDir, 'index.html'), `<!doctype html>
<html lang="zh"><head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="robots" content="noindex,nofollow">
<title>知屿 · 学习笔记</title>
<script id="notes-start">${startup}</script>
${preload}
<script type="module" fetchpriority="high" src="/notes-app/${entry.fileName}" onerror="document.getElementById('status').textContent='加载失败，请刷新重试'"></script>
<style>${css}</style>
</head><body><div id="workspace">
<div id="status" role="status" style="display:grid;height:100dvh;place-items:center;background:#f5f7fa;color:#435368">正在打开知屿…</div>
</div></body></html>`)
