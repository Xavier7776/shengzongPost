# MindStack 原生 Rust 服务

本目录是独立的 Axum 服务与浏览器 WebAssembly 工作区。两端复用上层 `rust/` 的排课、账户校验、公共逻辑、界面树和接口规则。页面由 Maud 生成，浏览器事件通过 web-sys 绑定。构建和启动均不需要 Node、Next.js 或 React。浏览器运行 wasm-bindgen 生成的加载器。题库另外使用原站的 Tesseract.js 7 和 Wasm 识别引擎，业务交互由 Rust 控制。

## 独立源码

从仓库根目录运行 `sh native/export.sh ../zhiyu-rust`。目标目录必须尚不存在，避免覆盖其他项目。脚本复制两套 Rust 工作区、测试与静态资源，逐一检查是否混入旧的脚本、依赖清单或环境变量文件。保留的 app 和 features 路径只包含 CSS 和 JSON。导出包可以直接按下方步骤构建，无需安装 npm 依赖。数据库沿用既有表结构，导出包不含数据库、访问凭据或用户内容。

## 运行

准备 Rustup、系统链接器与 PostgreSQL。构建脚本用 curl、tar 和 OpenSSL 下载并校验锁定版本的 OCR 运行库和中英文模型。分享图需要支持中文的字体，容器已安装 fonts-wqy-zenhei，其他环境可通过 `MINDSTACK_OG_FONT` 指定字体文件。在 `native/` 执行以下命令，工具链文件会指定 Rust 和 Wasm 目标。

```sh
cargo install wasm-bindgen-cli --version 0.2.108 --locked
sh build.sh
export MINDSTACK_DATABASE_URL='postgresql://user@localhost/mindstack'
export MINDSTACK_ORIGIN='http://127.0.0.1:3898'
cargo run --release --locked -p mindstack-site
```

默认监听 `127.0.0.1:3898`。可用 `MINDSTACK_BIND` 覆盖。服务启动时对浏览器模块与样式表计算版本，更新资源后重建并重启服务。若移动二进制，设置 `MINDSTACK_ROOT` 指向包含 `dist/` 和 `assets/` 的目录，并保留相邻的 `../public/`。样式取自既有站点的 Tailwind 3 编译结果与阅读、打印样式。字体与图标在本地提供，许可证见 `assets/`。

首页导航图标与本地封面沿用原站的 AVIF 尺寸，保留原图作为回退。更换 `public/logo.png` 时同步更新 `assets/responsive/logo-{32,48,64}.avif`。服务启动时扫描同目录下的 `原文件名.扩展名-宽度.avif`，例如 `study-window.webp-640.avif` 对应 `/study-window.webp` 的 640w 候选图。浏览器按卡片宽度与像素密度选图。没有本地候选的封面直接使用原地址。

### 权限与数据

主连接设置只读模式，建议另配只读数据库账号。画廊点赞独立启用，需要显式提供 `MINDSTACK_LIKES_DATABASE_URL`、精确匹配浏览器来源的 `MINDSTACK_ORIGIN` 和服务端 `AUTH_RATE_LIMIT_SECRET`。写入用户仅需要画廊点赞和限流表的相关权限。未启用时点赞请求返回 503。默认只使用直连 IP。Vercel 容器入口在平台标志生效时只读取单个 x-vercel-forwarded-for 地址，其他部署不应启用这个选项。请勿将数据库 URL 或密钥写入前端或版本库。

### 账户与知屿

账户服务默认关闭。启用时另设 `MINDSTACK_ACCOUNT_DATABASE_URL`、`MINDSTACK_ORIGIN`、`NEXTAUTH_SECRET`。来源必须是 HTTPS 或本机回环 HTTP。使用具备账户、限流、通知、积分、互动、工作簿与学习表所需权限的独立账号。密钥至少 32 字节。同站迁移时，两套服务必须使用相同的密钥、来源与限流配置。登录使用 NextAuth v4 兼容的单个加密 Cookie。普通登录和退出使用同源 POST，原站的 NextAuth 客户端不能直接切换到新接口。

- 账号登录支持密码、管理员 GitHub 授权和退出。GitHub 需配置 `GITHUB_ID`、`GITHUB_SECRET`、`ADMIN_GITHUB_USERNAME`，回调路径为 `/api/auth/callback/github`。授权会检查登录名和已验证的主邮箱，并要求该邮箱对应当前数据库管理员。
- 注册、激活和密码邮件沿用 `RESEND_API_KEY`、`EMAIL_FROM`。未配置时不发送邮件。隔离验证无需配置真实凭据。
- `/study` 使用上海日期，服务端一次排出今天及未来三天，浏览器用 Rust Wasm 管理草稿、调整日期预算、暂停、恢复与记录保存。课程目录在 `assets/curriculum.json` 中，课程内容变更时需要同步这份快照。专用样式来自 `../features/desk/desk.module.css`。
- 学习工作台的课程目录和考试题库分别为 `/study?lesson=all` 与 `/study?exam=all`。课程、源码下载和考试共用同一个知识点 ID，例如 `/study?lesson=java-28`、`/study?source=java-28`、`/study?exam=java-28&n=1`。只允许下载内置示例。安装 JDK 17 后在仓库根目录运行 `node scripts/check-study-examples.mjs` 可编译并逐项对照预期输出。
- 主动考试和到期自测共用保存、批改、重试与排课逻辑。试题来自服务端题库，提交前仅下发当前题干。每日同章多次作答按最低掌握等级排课，每条记录单独保存。
- 项目实践案例在 `assets/project-guides.json` 中按课程 ID 关联。今日、未来和已完成任务共用同一份讲解。学习页底部的「项目实践 · 全部案例」可随时阅读，不会写入学习记录。登录后可用 `/study?project=project-6#project-6` 直达超时示例。
- Java 与 Agent 课程在 `assets/curriculum.json` 中使用成对的 `-read` 和 `-recall` 任务。`assets/article-quizzes.json` 按自测 ID 保存首日讲解、可选代码和轮换题目。选择「调整当天」里的「AI 系统工程」可优先学习 Agent。完成学习后的下一个学习日开始自测，未来三天按日期显示在今日任务下方，普通任务可点击提前完成，未来自测可预览或提前作答。完成记录按上海当天计时，原计划日期仅用于识别自定义任务，后续排课按实际完成时间重算。点击今日已完成任务可展开用时、笔记、批改和参考解法。
- 首页「Agent 每日一题」在 AI 工程各章间按日轮换，点「全部」或访问 `/study?exam=agent` 可选题。浏览不占用学习预算，交卷后记录用时、批改和复习日期。
- 自测走 `POST /api/admin/study-records` 的 `answer` 操作，按账号、上海日期和排课核对题目。先保存题干与原始回答，再由服务端复用 OPENCODE_GO_API_KEY，将本题、参考解法和回答发给模型。分数、反馈与练习建议随原答保存。模型不可用时可在当天重试或自评，未评分先按需再练安排。写入前会核对版本，防止覆盖已修改的记录。
- 自测分数低于 60 时次日到期，60–84 分间隔 2 天，连续达到 85 分及以上依次间隔 3、7、21、30 天。低于 85 分重置连续掌握次数。每个学习日列出全部到期和逾期复习，即使已用完当天时间也能逐项作答。每日时长只用于推荐新任务，用户指定的自定义任务不受这个目标限制。休息日和手动暂停日不自动排课。今日任务完成后，自动推荐一项未学内容，优先考虑当天设置的方向，再兼顾今天练得少的方向。保存后更新推荐和后续计划，浏览推荐不改变进度。可访问 `/study?more=all` 自选课程、练习和实践，`/study?more=free` 可记录其他学习。
- `/shop` 预渲染头像框和鼠标效果两个标签页，同步提供两个目录各自的查询、购买和装备接口。价格与余额只从数据库读取，扣分、所有权和积分流水在同一事务中提交。公开连接需能查询商品目录和当前账号的装备、积分及所有权。账户连接需具备交易相关写入权限。光标资源沿用 `../public/cursor-effects/`。
- 手机同步的配对码只能使用一次。撤销、令牌校验和记录去重均在 PostgreSQL 完成。研究工作簿和学习计划按账号与版本写入。

### 验证

```sh
cargo fmt --all --check
cargo test --workspace --all-features --locked
```

数据库集成测试使用一次性空 PostgreSQL 17 数据库，使用支持 `\restrict` 的 psql。以下操作仅针对新建测试库，和运行时数据库分开。测试数据含未发布文章、停用项目、待审评论和榜单。

```sh
psql -X "$MINDSTACK_TEST_DATABASE_URL" -1 -v ON_ERROR_STOP=1 -f ../docs/data/neon-public-baseline.sql
# Bash
for f in ../supabase/migrations/0{57..71}_*.sql; do
  psql -X "$MINDSTACK_TEST_DATABASE_URL" -1 -v ON_ERROR_STOP=1 -f "$f" || exit 1
done
psql -X "$MINDSTACK_TEST_DATABASE_URL" -1 -v ON_ERROR_STOP=1 -f tests/fixture.sql
cargo test --workspace --all-features --locked -- --include-ignored
```

### 切换前仍需完成的工作

当前覆盖首页、博客列表和阅读页、搜索、作品列表与详情和打印页、Skills 与 GitHub 榜单、技能详情、画廊，以及对应的公开数据、RSS、站点地图和 robots.txt。这里没有把缺失的路由代理给原站。未实现路径会返回 404。

本轮增加登录、注册、验证、管理员登录、通知中心、积分商城和知屿今日任务，以及收藏、点赞、关注、积分、通知、手机配对同步、研究工作簿等接口。真实 GitHub 授权和邮件投递仍需部署环境验证。

### 笔记、题库、考试和管理后台

- `/notes` 支持访客空间、管理员私有笔记、目录、正文搜索、基础富文本、截图、阅读模式、自动保存、回收站与版本冲突提示。文档沿用原来的 JSON 格式，原图按需读取。每次写入重新校验来源、账号与所属空间。
- 历史版本按原有数据库触发器保留最近 30 个版本，恢复时检查当前版本。支持仅找回移除的截图。截图收件箱提供暂存、去重、丢弃、归档和应用已有分析计划的接口。可通过截图整理暂存图片、分析后确认归档或只保存原图。直接附加的图片可从原图窗口分析。
- 知屿历史记录可按任务、笔记和刷题搜索，打开当日条目。题库的练习结果和答题计数在同一条数据库语句内保存。工作台增量读取与同步接口支持按版本返回内容，使用事件编号处理重试，解除关联后保留空值以防旧设备恢复过期关联。
- `/study/questions` 和 `/study/questions/experiments` 分开读取普通项目与实验记录。支持题目及图片编辑、收藏、归档、筛选、错题练习和切换阅读布局。图片限制为静态 PNG、JPEG 和 WebP。在浏览器内缩放压缩题图并识别中英文。识别结果可预览、插入或舍弃，识别不向外部服务发送图片。
- `/exams` 使用原有科目数据和样式，答题、错题重练、标记、CSV 和制表符解析、中文结构诊断均在浏览器 Rust Wasm 中运行。科目进度沿用标签页的 sessionStorage。静态文案和示例位于 `assets/exams.json`。训练样品来自 `../public/training/`。构建时还需保留原仓库的 CSS、JSON 和 public 资源。
- `/admin` 支持文章筛选、草稿、发布、分屏预览、批量操作、评论与投稿审核。轮播、项目、商城商品支持基础编辑，图库可编辑元数据和删除图片，博文插图可搜索、复制链接和删除。访客统计包含访问量、独立访客、今日访问、人均浏览页数和每日趋势。写入连接还需要相应业务表、序列的权限。请在独立测试库验证写入。两个测试共享的临时账号仅在隔离数据库测试中创建。

### 公开页面

- `/labs/drone.html` 在浏览器内通过 Rust Wasm 驱动换站、撤销、演示和试飞。
- 首页、画廊使用 `/api/og`，文章、作品使用详情地址下的 `opengraph-image`。公开页面按 `MINDSTACK_ORIGIN` 生成规范地址和分享元数据。请将该值设为对外服务的 HTTPS 来源。

### 个人主页、投稿和研究

- `/profile` 可编辑资料、设置本地偏好和通过邮件验证码修改密码。`/profile/{userId}` 展示公开信息、关注、粉丝和喜欢的文章。仅本人可见收藏夹和浏览器本地阅读记录。`/dashboard` 可投稿、修改本人已发布的文章、查看审核结果和重提退稿。阅读页提供关注、赞踩、收藏、评论、阅读计分和可信附件下载。联系表单沿用邮件服务。订阅、访问统计和 CSP 报告提供服务端入口。
- `/admin/learn` 核对关联、正文、结构、刊期和最近合规刊期的公网状态。按上海时间展示 7 天与 30 天日历，同一浏览器同类提醒间隔 24 小时。`/admin/learn/archive` 提供精读索引和日期筛选。公开 `/learn` 跳转到博客。
- `/skills/research` 提供研究配置、人工反馈、文本流、日志和历史研报。为登录用户设置公开的 `MINDSTACK_RESEARCH_URL`，使用无密钥的 WSS 服务地址。本机开发允许回环 WS。仅点击生成后创建连接，连接成功后按请求编号扣费，发送研究指令。扣费和外部任务并非同一事务，外部失败没有自动退款。上线前需要验证服务鉴权、限额、断线和对账流程。
- `/skills/research?view=sheets` 可分页浏览工作表、编辑普通单元格、手动保存和下载 JSON 副本。写入携带版本，冲突时保留本地编辑。支持区域粘贴、撤销重做、基本样式、工作表管理、常用算术、SUM、AVERAGE、MIN、MAX、COUNT、ABS 和 ROUND。支持跨表重算和合并单元格。多人实时协同及特定扩展格式仍有限制，复杂工作簿请保留原始副本。

### 媒体上传

- 使用 `GITHUB_ASSET_TOKEN`，缺省时沿用 `GITHUB_TOKEN`。仅授予专用资源仓库所需的 Contents 写权限。`GITHUB_ASSET_REPOSITORY` 和 `GITHUB_ASSET_BRANCH` 沿用原站配置，分支限于 `assets/` 下的资源分支。测试环境不要设置生产凭据。文件以公开 GitHub 原始地址提供，不适用于私有文档。数据库操作失败可能留下没有记录的远端文件，服务不会自动删除或重复写入。
- 头像、投稿图片、文章插图、Markdown 附件、画廊、轮播、项目和 GIF 光标支持上传。头像按方向校正后居中裁剪为 200 × 200，与旧版的自动选取焦点有差异。Markdown 只接受 UTF-8 文本。项目托管封面根据当前资源仓库的固定版本地址回填资源 ID。宠物素材浏览和导入复用原资源仓库，下载限制为指定站点并先检查拼图尺寸。删除图库、博文插图和项目时只清理配置仓库中由当前资源分支管理的文件。图库清理失败时保留记录供重试，插图和项目清理失败时仅记日志。旧存储 ID 不触发远程删除。

### 知屿学习和备份

- 笔记助手支持查看出处、追问、会话搜索与删除、生成自测题、复习计划和评分。知识图谱可按目录和相邻笔记过滤、搜索、拖动、缩放和增删双向关联。学习主页从学习记录生成摘要、薄弱点和学习路径。
- 设置服务端 `OPENCODE_GO_API_KEY` 以启用笔记分析、问答、排版和学习计划建议。仅在明确启用 `NOTES_GUEST_AI=true` 时允许访客调用。模型请求会发送所选笔记内容、截图或问题，自动总结需要用户打开开关。
- 完整备份沿用 `zhiyu-backup-1`，使用迁移 070 提供的快照函数。恢复前会下载当前空间的备份，校验分段、图片、正文和目标空间版本。确认后会替换当前空间的 12 张笔记相关表中的个人记录。备份是明文 JSON，请妥善保管。
- 题库和实验记录支持分开导入导出。导入前先检查各条记录，提交按记录执行，中断后可再次选择同一文件跳过已导入的条目。

### 精读发布与文章编辑

- 精读发布使用 `LEARN_PUBLISH_SECRET`，密钥至少 32 字节。发布入口需要配置账户写入连接，校验时间戳、原始请求签名、上海日期、引用、版本和结构。只对允许的来源执行无重定向核验。已存在的文章只能由管理员提交带旧指纹的修订。公开页可见性单独回读，返回 `public_pending` 时请先核对文章状态。
- 投稿和后台共用富文本工具栏，支持源码、分屏实时预览、YouTube 和 Bilibili 视频嵌入。首次进入富文本时会从已清洗的预览生成可编辑内容，开始编辑后按 HTML 保存。支持常用文字格式、链接、列表、插图和基本表格。粘贴时在惰性模板中解析 HTML，按编辑器允许的节点重建。支持层级列表、引用、代码、带合并区域的文章表格、链接和常见字形。笔记沿用原文档协议，表格转为制表符分隔的代码块，链接保留可见文字。不会导入脚本、任意 CSS、内嵌网页或 Office 专有对象。

### 研究表格和图谱

研究工作台加载带 IronCalc 的独立 WebAssembly 构建。工作簿在浏览器中跨页签重算，包含条件汇总、逻辑、文本、日期和查找。共享公式按起点展开为独立公式，保留绝对引用和样式。数组展开区域只读，保存时仅写入公式起点。缺失起点显示 #REF!，未识别的函数显示引擎错误，不复用旧值。函数覆盖范围取决于 IronCalc。合并区域采用工作表的 mergeData，拖选、Shift 加点击或方向键扩选后操作。取消合并时可再次看到非首格数据。合并操作支持撤销、重做以及跨页显示。

图谱保留笔记原始顺序，目录按行排布，组内使用同心椭圆。画布宽度小于 620 像素时调整列数和节点间距。拖动时关联节点跟随，减少动态效果偏好生效时直接定位。

### 维护命令

从仓库根目录使用 Rust 1.101.0 构建一次。以下示例用默认的 Cargo 输出目录。无参数启动 HTTP 服务，传入子命令只执行一次任务。部署时沿用现有调度，不要重复注册定时任务。

```sh
cargo build --release --locked --manifest-path native/Cargo.toml -p mindstack-site
site=./native/target/release/mindstack-site
"$site" --help
"$site" learn:validate candidate.json
```

完整仓库中的同名 npm 命令也调用 Rust。首次使用离线校验前应准备好锁定的依赖。导出包可直接用二进制，不需要 npm。

| 命令 | 输入和行为 |
| --- | --- |
| `learn:validate FILE` | 离线核对上海当日的 v1 或 v2 精读候选。输出 JSON、指纹和字节数，失败返回非零退出码。不读取数据库、不联网、不发布。 |
| `study:nightly [KEY_FILE]` | 以北京时间 23 点为界，按管理员和日期去重。当天有学习记录才使用 `OPENCODE_GO_API_KEY` 或密钥文件调用 OpenCode Go。 |
| `crawl:skills` 和 `crawl:trending` | 请求 GitHub，可设 `GITHUB_TOKEN`。Skills 按来源更新，趋势按仓库、周期和日期更新并清理 30 天以前的快照。 |
| `cursor:fetch`、`cursor:sprites`、`cursor:posters` | 同步拼图和封面到 `public/cursor-effects`。支持 `--key KEY`、`--all`、`--dump KEY`，新建记录需同时指定 `--key KEY --insert`。 |
| `search:metrics FILE` | JSON 文件包含 `judgment`、`response` 和可选的毫秒样本数组 `samples`。输出 Recall@20、MRR@10、nDCG@10 及延迟分位数。 |
| `search:replay SNAPSHOT REPORT [JUDGMENTS] [QUERY.sql]` | 需专用的本机 PostgreSQL 连接 `MINDSTACK_REPLAY_DATABASE_URL`。导入会话临时表后只读回放，检查排序、分页和分类计数。默认使用内置评测集和站内查询，替代基线使用与 `native/sql/search.sql` 同参数及返回列的可信 SQL。报告文件必须尚不存在。 |
| `db:apply FILE` | 向 PostgreSQL 提交整份 SQL，支持带分号的函数体。发生错误终止执行。执行前核实目标数据库和迁移授权。 |
| `db:backup` | 需 `PG_DUMP_PATH`、`BACKUP_DATABASE_URL`、`BACKUP_CERTIFICATE`、`BACKUP_DIRECTORY`。使用 Neon 直连和只读导出，生成 CMS 密文及清单。可指定 `OPENSSL_PATH`、`BACKUP_CA_CERTIFICATE` 和 `BACKUP_SNAPSHOT`。 |
| `db:check` 和 `db:verify FILE` | 前者用恢复证书测试合成数据加密、解密和损坏拒绝。后者核验现有密文及 PGDMP 文件头。使用 `BACKUP_PORTABLE_KEY` 或 Windows 的 `BACKUP_KEY_DIRECTORY` 和随包的 `scripts/backup-key.ps1`。解密在内存中执行，上限 256 MiB。 |
| `db:restore FILE HOST` | 需 `PG_RESTORE_PATH` 和 `RESTORE_DATABASE_URL`，仅允许核实过的 Neon 直连主机及专用 `m11_backup_restore` 数据库。核验通过后才启动单事务恢复。 |

复盘、抓取、素材同步及迁移使用 `DATABASE_URL`，缺省时使用 `MINDSTACK_ACCOUNT_DATABASE_URL`。这些命令可读取本地 `.env.local`。搜索回放和数据库备份使用各自的环境变量。备份和恢复依赖外部 OpenSSL 和 PostgreSQL 客户端工具。

### 上线范围

独立包不接管原站域名。保留原部署供核对和回滚。正式切换前仍需核实代理与限流、旧会话和 OAuth、邮件、外部模型、素材写入、精读来源可用性、各端视觉和交互一致性。原站开发用调试登录在独立服务始终返回 403。
