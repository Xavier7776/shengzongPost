# AGENTS.md

本文件是给 AI 编码助手看的唯一事实来源。项目概览与人类向说明见 `README.md`。

## 1. 技术栈（以 `package.json` 为准）

| 项 | 实际版本 | 备注 |
| --- | --- | --- |
| Next.js | `^16.4.6` | App Router；请求参数、cookies/headers 使用异步 API |
| React | `^19.3.0` | React DOM 与配套类型保持19；未启用 React Compiler |
| Tailwind CSS | `^3.4.1` | **不是** Tailwind 4；配置见 `tailwind.config.ts` |
| 主数据库 | Neon PostgreSQL（`@neondatabase/serverless`） | 服务端直连；博客授权不依赖 RLS，见第 7 节 |
| 认证 | NextAuth v4（GitHub OAuth + credentials），JWT | `session.user.id` 是真实 DB id |
| 编辑器 | Tiptap + lowlight（CodeBlockLowlight） | 另有 `marked` 做 markdown → HTML |
| 测试 | Vitest + Testing Library | 配置见 `vitest.config.mts` |

其他运行时依赖：`three`、`recharts`、`lucide-react`、`sharp`、`resend`、`qrcode.react`、`bcryptjs`。

**框架已在 M12 升级为 Next16/React19；Tailwind仍为3。以 package.json 和锁文件为准，历史阶段记录不代表当前版本。**

## 2. 命令

本地路径：`E:\post\shengzongPost`（远端 `github.com/Xavier7776/shengzongPost`）。

```bash
npm run dev           # 开发服务器
npm run build         # 生产构建（见下方 Windows 注意）
npm run start         # 启动构建产物
npm run lint          # ESLint CLI
npm run typecheck     # tsc --noEmit（含 scripts/）
npm test              # vitest run；文件/用例数以当前执行结果为准
npm run test:watch

npm run crawl:skills    # 爬取 AI Agent Skills → Neon
npm run crawl:trending  # 爬取 GitHub Trending → Neon
npm run db:apply        # 应用 supabase/migrations 下的迁移
npm run cursor:fetch    # 抓取光标特效素材
```

**Windows 构建注意**：`npm run build` 可能因 `TMP` 指向 `%TEMP%` 而失败。有两种已复现的
报错形态，**都是环境噪音，与业务代码无关**：

- `EPERM: operation not permitted, scandir '...\AppData\Local\Temp\LISF_*.tmp'`
- `glob error [EACCES: permission denied, scandir '...\AppData\Local\Temp\socket_*']`
  （`next/dist/compiled/glob` 扫到系统 Temp 里其他进程的 Node IPC socket，被 webpack 计为编译错误）

绕法：把 `TMP`/`TEMP` 指向项目内干净空目录（该目录需在 `.gitignore` 内）。

```bash
mkdir -p .tmpbuild && TMP="$PWD/.tmpbuild" TEMP="$PWD/.tmpbuild" npx next build
```

> 已用 `git stash` 对照实验确认：在**未改动的提交**上同样复现此报错，
> 故排查构建失败时不要先怀疑业务代码。

数据库变更用 `npm run db:apply <migration-file>`（等价于
`node scripts/apply-migration.mjs <migration-file>`），迁移文件统一放在 `supabase/migrations/`。

> 历史迁移不完整，不能直接从零建库。新建空白隔离库使用 `docs/data/neon-public-baseline.sql`，见第 7 节。

## 3. 目录结构

```
app/          路由（App Router）。页面应尽量薄，只做取数 + 组装
  api/        博客、账户与研究工作台接口路由
components/   博客侧共享 UI（ui / layout / sections / admin / shop 等）
features/     业务模块（模块内自带 components / stores / lib）
  editor/           编辑器内核，与业务无关、可复用
  admin-posts/      管理员发文
  submissions/      用户投稿
  research/         Research 工作台、运行 hook、协议映射与分区视图
  profile/          资料设置、用户主页、数据 hooks 与展示组件
lib/          博客侧数据访问与工具
  db/         数据访问层，按域拆分（analytics, comments, points, posts, ...）
  db.ts       仅作为 lib/db/* 的 barrel 重新导出
  db-search.ts / db-skills.ts / db-trending.ts / db-works.ts  尚未迁入 db/，计划合入
  data.ts     静态兜底数据（HERO_SLIDES 是 Hero 的 DB 降级兜底，勿整体删除）
shared/       跨模块通用能力（当前只有 hooks.ts 与 ui/SpriteCanvas.tsx）
supabase/migrations/   博客历史增量迁移（沿用目录名；056 尚未应用）
__tests__/   Vitest 用例
```

**两条历史文档写错的事实**：`app/(main)/` 这个路由组**并不存在**；
顶层 `stores/` 已删除。

### 3.1 已移除的子应用

OnlyUs 已于 2026-11-12 按用户要求移出本项目；其路由、模块、门禁、推送云函数、
专属 Supabase 迁移和依赖已移除，不要从旧记录恢复。`shared/hooks.ts` 与
`shared/ui/SpriteCanvas.tsx` 仍供博客使用。`public/sw.js` 仅用于清理旧缓存并注销
历史 Service Worker，不再提供缓存或推送。此次代码移除不操作远端数据库。

## 4. 三条产品线

项目已从个人博客扩展为三条业务线，改动前先判断自己碰的是哪一条：

1. **内容站** — `/`（Hero）、`/blog`、`/work`、`/gallery`、`/skills`、`/projects`
2. **用户社区与商店** — `/profile`、`/shop`（积分 + 头像框）、`/notifications`、`/dashboard`
3. **Research Agent 工作台** — `/skills/research`（`MultiAgentHub.tsx`）

关于 `/projects` 提供 Research 电子表格入口 `/skills/research?view=sheets`。
Univer 开源表格仅在进入电子表格分区后加载；账号独立工作簿存储于 `research_workbooks`（迁移 057），
GET / PUT `/api/research/workbook` 使用服务端会话和 revision 乐观锁，保存上限 4 MB。
057 已在隔离 Neon 分支完成浏览器保存恢复与冲突验证，并于 2026-11-15 应用至主库，仅新增表。
切换分区保留编辑器，切换账号销毁旧实例。无商业插件、Office 文件转换或协作服务依赖。

## 5. 开发约定

- **默认交付流程**：除非用户另有说明，每次完成本仓库的修改并验证后，提交本次任务的改动、推送工作分支、创建或更新 PR。跟进 CI，修复本次改动引起的问题。检查通过且满足仓库合并条件后，直接将 PR 合并到目标分支（默认 `main`），核实合并结果并回复 PR 链接和合并提交。遇到无法自行解决的权限、审批或检查阻塞时，说明具体原因和当前状态。
- **字体**：由 `app/layout.tsx` 用 `next/font`（DM Sans / DM Mono）自托管。
  不要再往 CSS 里加 `fonts.googleapis.com` 的 `@import`，会造成渲染阻塞。
  > ⚠️ 曾发生过一次静默回归：`layout.tsx` 的 `next/font` 与 `app/globals.css` 的
  > `@import` 被**分别**移除，导致两套加载机制同时消失、DM Sans 完全不加载
  > （`--font-switzer` 静默回退到 `system-ui`，页面不报错但字体全错）。
  > 因此：**移除 `next/font` 前必须确认已有替代加载方式**，`app/globals.css`
  > 的 `:root` 变量只是兜底声明，不会加载任何字体。
- **CSS**：只有 `app/globals.css` 生效。仓库根目录若再出现 `globals.css` 是残留，
  它不在 `tailwind.config.ts` 的 content globs（`pages/` `components/` `app/`）内。
- **Tailwind content**：新增组件目录后记得补 `tailwind.config.ts` 的 `content`。
  `./features/**` 与 `./shared/**` 已加入；漏掉会导致对应目录下**所有 Tailwind 类被 purge**。
- **ISR**：`lib/db/_core.ts` 的冷启动重试 Proxy 刻意不传 `cache: 'no-store'`，
  否则会触发 `DYNAMIC_SERVER_USAGE` 导致静态导出失败。不要"顺手"加上。
- **Service Worker**：`public/sw.js` 为历史客户端的注销入口，仅清理 `mindstack-v*` 自有缓存；不能新增注册、缓存或推送功能。
- **Markdown**：`work/[slug]` 与 `skills/[slug]` 各自配置 `marked` 并
  `dangerouslySetInnerHTML`，目前无 sanitizer，是已知的 XSS 风险点（见第 6 节 Batch 5）。
- **不要提交**：`.env*`、`.claude`、`.trae`、`.workbuddy`、`supabase/.temp/`（已在 `.gitignore`）。

## 6. 当前重构：冗余清理与模块拆分

前提：**最近一次 main 提交已删除约 900 行死代码并把 `lib/db.ts` 拆成域模块，
因此不要做大范围删除。** 先处理冗余，再拆大模块。按批次推进，每批结束跑
`npm test` + `npm run build` + `git diff --check` 验证。

- **Batch 1（低风险清理，已完成）**
  - `/api/public` 是 `/api/posts/public` 的逐字节副本 → 已改为 307 兼容转发；
    确认无流量后可整体删除（保留方 `/api/posts/public` 被 `dashboard/edit` 与 `SearchClient` 调用）
  - `supabase/.temp/` 已从 git 移除并加入 `.gitignore`（内含 project-ref / pooler-url）
  - 删除 4 个无引用的重复 WebP（`public/cursor-effects/` 下 `feixue3*` / `lumiboba1*`）
  - `components/PWARegister.tsx` 被 `app/layout.tsx` 导入但从未渲染 → 组件与导入均已删除
  - `public/sw.js` 重写：缓存版本 `v1` → `v2`，补私有路径排除，修复推送图标
    （原 `/icon-192.png` 不存在，已改为 `/apple-icon.png`）
  - 根目录 `globals.css`（从未被导入）已删除，其中**仍在被代码引用的**动画
    （`aurora-spin`、`pointsToastIn`、`masonryIn`）与 `.frame-*` 头像框规则已迁入
    `app/globals.css` —— 这些在删之前是静默失效的
- **Batch 2（已完成）** 共享编辑器内核
  - `features/editor/`（内核，与业务无关）：`extensions.ts` / `markdown.ts` / `types.ts` /
    `VideoEmbed.ts` / `EditorToolbar.tsx` / `EditorBody.tsx`（含 `EditorPreview`、`EditorErrorBar`）/
    `PostMetaForm.tsx` / `useEditorDialogs.ts` / `useImageUpload.ts` /
    （已移除 AI 流式写作）
  - `features/admin-posts/AdminPostEditor.tsx` + `AttachmentsPanel.tsx`（取代 48 KB 的
    `components/admin/PostEditor.tsx`）
  - `features/submissions/UserPostEditor.tsx`（取代 43 KB 的
    `components/dashboard/UserPostEditor.tsx`）
  - 差异全部参数化，未复制代码：占位文案、预览路由标签、错误条是否可关闭、
    AI 供应商切换与 rewrite 模式、附件面板、封面换图前删旧图、slug 手自动策略、保存端点
  - `tailwind.config.ts` 已补 `./features/**` 与 `./shared/**` content glob
    （漏掉会导致 features/ 下所有 Tailwind 类被 purge）
- **Batch 1.5（已完成）** 死代码清扫（第二轮，独立于 Batch 1）
  - 删除 7 个零导入零引用文件（1,021 行）：`components/sections/TableOfContents.tsx`(387)、
    `components/sections/NameCard.tsx`(231)、`components/ui/CommandPalette.tsx`(217)、
    `components/sections/FeaturedGallery.tsx`(73)、`components/sections/ProjectItem.tsx`(46)、
    `components/layout/Footer.tsx`(46)、`components/onlyus/OnlyUsEntryCard.tsx`(21)
  - `TableOfContents` 已被 `BlogToc` + `WorkTocClient` 取代；`CommandPalette` 由
    `Navbar` 自行实现的 ⌘K → `/search` 取代（Navbar 内的命令面板引用已同步移除）
  - 依赖清理：移除 `@testing-library/user-event`、`@types/bcryptjs`（bcryptjs v3 自带类型）；
    `@dietrichgebert/ponytail` 移入 devDependencies（仅 `opencode.json` 的 CLI plugin 使用）；
    `@tiptap/pm` 是 Tiptap 必需 peer dep，**不可删**
  - `tsconfig.json` 从 `exclude` 移除 `scripts`，928 行爬虫纳入类型检查
  - **图片存储（2026-11-12）**：新上传改用 `lib/github-assets.ts`，保持 `uploadLarge` 的调用契约。
    Next 使用内置图片优化，旧自定义 loader 与上传 SDK 已移除。历史图片及下载只读兼容，
    不执行旧存储服务的删除，也不批量迁移现有数据库地址。
    图片/附件存入 `assets/` 专属分支的 `uploads/` 目录，返回固定 Commit SHA 的 Raw URL；
    `GITHUB_ASSET_TOKEN` 必须留在服务端，资源分支不允许指向 main。
- **Batch 3（已完成）**
  - Research 收敛到 `features/research/`：`MultiAgentHub.tsx` 负责组装；
    `useResearch.ts` 保留运行状态、积分扣费、WebSocket、历史研报与清理逻辑；
    `lib/research.ts` 保存原有配置、类型及协议映射，分区视图与弹窗位于 `components/`
  - Profile 收敛到 `features/profile/`：`ProfileSettings.tsx` / `UserProfile.tsx` 负责组装；
    两个 hooks 保留数据加载与交互状态；资料、安全、偏好、外观与桌面/移动主页拆为组件
  - `/skills/research`、`/profile`、`/profile/[userId]` 保留原 URL；路由只组装业务组件，
    原有认证跳转、密码校验、收藏/浏览记录的本人可见条件与 Suspense 边界均保留
  - 新增路由回归测试，覆盖扣费与报告保存、积分不足、资料保存、密码校验与私密标签
  - 验证：67 个测试、类型检查、ESLint 通过；补齐本地 `.env.local` 后，
    `npm run build` 完整通过，93 个静态页面生成完成；真实登录、资料保存与研究服务
    端到端联调尚未执行。环境文件保持 Git 忽略，不提交密钥
- **Batch 4（历史）** 曾完成独立子应用的模块拆分；该子应用现已移除，见 3.1。
- **Batch 5（下一步）** 统一 markdown 渲染与消毒到 `shared/markdown/`（顺带修 XSS）；
  `lib/db-{search,skills,trending,works}.ts` 迁入 `lib/db/` 并留 re-export shim；
  跑 Knip；`@types/three` 移到 devDependencies
目标结构：`app/` 只留薄路由；业务收敛到
`features/{blog,work,gallery,editor,profile,community,shop,research}`；
通用能力到 `shared/{ui,markdown,auth,upload,validation}`；数据访问统一在 `lib/db/`。

## 7. 已知遗留

按风险从高到低：

1. **历史迁移不完整** — `supabase/migrations/` 保留博客增量迁移，沿用旧目录名。
   已移除独立子应用的 `schema.sql` 与 032–043，不要从旧记录将其当作博客基线。
   博客 public 的实测重建基线在 `docs/data/neon-public-baseline.sql`，只用于新建空白隔离库；
   不得交给旧迁移脚本或生产。054/055 已存在，056 仍未获批；托管 `neon_auth` 独立处理。
   漂移/恢复历史证据见 `docs/data/schema-drift-report.md`，历史审计文件不代表现有模块列表。
2. **`/admin` 无入口（已修复）** — 此前 `Navbar` 与 `UserMenu` 都没有后台链接，
   只能手敲 URL。现已补：桌面端在 `UserMenu`，移动端抽屉在 `Navbar`
   （均以 `role === 'admin'` 收敛）。
3. **Now 已移除（2026-11-15）** — 按用户要求删除 `/now` 页面和导航项，不再恢复该板块。
4. **爬虫无调度** — `crawl:skills` / `crawl:trending` 只提供了 npm 脚本，
   尚未接入任何定时调度（原 `AGENTS.md` 声称的「每天 10:00 自动爬取」并不存在）。
5. **markdown 无消毒** — `work/[slug]` 与 `skills/[slug]` 用
   `dangerouslySetInnerHTML` 渲染 `marked` 输出，无 sanitizer，存在 XSS 风险。
6. **爬虫无调度** — 已核实：仓库内既无 `.github/workflows/` 也无 `vercel.json`，
   `crawl:skills` / `crawl:trending` 只是手动脚本，「每天 10:00 自动爬取」并未实现。
7. `README.md` 已覆盖三条产品线；`docs/项目整理计划-2026-09-10.md` 保留了
   本轮审计的完整证据链（导入图分析、双栈数据层、死代码判定依据）。

> 已核实**不成立**、勿再当遗留项的两条旧说法：
> ①「`{app` 与 `blog` 两个空目录」—— 当前根目录已无此二目录；
> ②「ESLint 配置缺失」—— `.eslintrc.json` 存在（`extends: next/core-web-vitals`）。

M11 实际核对：Neon `public.notifications`、`research_reports`、`visitor_tracking`
启用历史 RLS；notifications/visitor_tracking 的策略为宽松 `true`，owner 可绕过 RLS。
不能把它们当作用户隔离。授权仍依赖博客服务端会话、角色与所有权检查；实际 Vercel
角色/最小权限未证明，不因重建基线而修改 GRANT、角色或生产 DSN。

## 8. 模型服务移出 Web（2026-10-09）
- 站点不再提供 `/api/ai/write`、`/api/ai/write-gemini`、`/api/ai/comment` 和 `/api/ai/review-comment`；后台/投稿编辑器只提供人工编辑与本地 Slug 生成。
- 新评论默认 `pending`，由现有管理员评论审核界面批准或拒绝；不要为了恢复自动审核而直接公开未审评论。
- 每日精读沿用 ChatGPT 08:30 任务；生产写入通道仍阻断，生成不等于发布。收费 OpenAI 手动脚本与 workflow 已撤除，不启用第二调度，不通过密钥绕过安全检查。Web 保留现有严格校验的 HMAC 发布接口，不新增模型调用。
- `npm run learn:validate -- <candidate.json>` 只做当日候选离线校验，复用 `lib/learn/document.ts` 与 `publication-contract.ts`；不联网、不写库，不是已验证的任务发布适配器。056 仍为候选，生产 DDL 须单独批准，禁止补写或覆盖旧刊。
- 保留 `/skills/research` 研究工作台。

<!-- BEGIN:nextjs-agent-rules -->

## This is NOT the Next.js you know

This version has breaking changes — APIs, conventions, and file structure may all differ from your training data. Read the relevant guide in `node_modules/next/dist/docs/` (resolved from this file's directory; in monorepos the `next` package may not be visible from the repo root) before writing any code. Heed deprecation notices.

This block is written and re-added by `next dev` — verify at `node_modules/next/dist/server/lib/generate-agent-files.js`. Removing it from a diff only re-creates the uncommitted change; committing it with your work keeps the tree clean.

<!-- END:nextjs-agent-rules -->
