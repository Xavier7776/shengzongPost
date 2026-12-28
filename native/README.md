# MindStack 原生 Rust 服务

本目录是独立的 Axum 服务与浏览器 WebAssembly 工作区。两端复用上层 `rust/` 的排课、账户校验、公共逻辑、界面树和接口规则。页面由 Maud 生成，浏览器事件通过 web-sys 绑定。构建和启动均不需要 Node、Next.js 或 React。浏览器仍需运行 wasm-bindgen 生成的 JavaScript 加载器。

## 运行

准备 Rustup、系统链接器与 PostgreSQL。在 `native/` 执行以下命令，工具链文件会指定 Rust 和 Wasm 目标。

```sh
cargo install wasm-bindgen-cli --version 0.2.108 --locked
sh build.sh
export MINDSTACK_DATABASE_URL='postgresql://user@localhost/mindstack'
export MINDSTACK_ORIGIN='http://127.0.0.1:3898'
cargo run --release --locked -p mindstack-site
```

默认监听 `127.0.0.1:3898`。可用 `MINDSTACK_BIND` 覆盖。服务启动时对浏览器模块与样式表计算版本，更新资源后重建并重启服务。若移动二进制，设置 `MINDSTACK_ROOT` 指向包含 `dist/` 和 `assets/` 的目录，并保留相邻的 `../public/`。样式取自既有站点的 Tailwind 3 编译结果与阅读、打印样式。字体与图标在本地提供，许可证见 `assets/`。

### 权限与数据

主连接设置只读模式，建议另配只读数据库账号。画廊点赞独立启用，需要显式提供 `MINDSTACK_LIKES_DATABASE_URL`、精确匹配浏览器来源的 `MINDSTACK_ORIGIN` 和服务端 `AUTH_RATE_LIMIT_SECRET`。写入用户仅需要画廊点赞和限流表的相关权限。未启用时点赞请求返回 503。限流按直连 IP 计数，未接入受信代理，不能直接部署到共享反向代理后面。请勿将数据库 URL 或密钥写入前端或版本库。

### 账户与知屿

账户服务默认关闭。启用时另设 `MINDSTACK_ACCOUNT_DATABASE_URL`、`MINDSTACK_ORIGIN`、`NEXTAUTH_SECRET`。来源必须是 HTTPS 或本机回环 HTTP。使用具备账户、限流、通知、积分、互动、工作簿与学习表所需权限的独立账号。密钥至少 32 字节。同站迁移时，两套服务必须使用相同的密钥、来源与限流配置。登录使用 NextAuth v4 兼容的单个加密 Cookie。普通登录和退出使用同源 POST，原站的 NextAuth 客户端不能直接切换到新接口。

- 账号登录支持密码、管理员 GitHub 授权和退出。GitHub 需配置 `GITHUB_ID`、`GITHUB_SECRET`、`ADMIN_GITHUB_USERNAME`，回调路径为 `/api/auth/callback/github`。授权会检查登录名和已验证的主邮箱，并要求该邮箱对应当前数据库管理员。
- 注册、激活和密码邮件沿用 `RESEND_API_KEY`、`EMAIL_FROM`。未配置时不发送邮件。隔离验证无需配置真实凭据。
- `/study` 使用上海日期，服务端一次排出今天及未来三天，浏览器用 Rust Wasm 管理草稿、调整日期预算、暂停、恢复与记录保存。课程目录在 `assets/curriculum.json` 中，课程内容变更时需要同步这份快照。专用样式来自 `../features/desk/desk.module.css`。
- `/shop` 预渲染头像框和鼠标效果两个标签页，同步提供两个目录各自的查询、购买和装备接口。价格与余额只从数据库读取，扣分、所有权和积分流水在同一事务中提交。公开连接需能查询商品目录和当前账号的装备、积分及所有权。账户连接需具备交易相关写入权限。光标资源沿用 `../public/cursor-effects/`。
- 手机同步的配对码只能使用一次。撤销、令牌校验和记录去重均在 PostgreSQL 完成。研究工作簿和学习计划按账号与版本写入。

### 验证

```sh
cargo fmt --all --check
cargo test --workspace --locked
```

数据库集成测试使用一次性空 PostgreSQL 17 数据库，使用支持 `\restrict` 的 psql。以下操作仅针对新建测试库，和运行时数据库分开。测试数据含未发布文章、停用项目、待审评论和榜单。

```sh
psql -X "$MINDSTACK_TEST_DATABASE_URL" -1 -v ON_ERROR_STOP=1 -f ../docs/data/neon-public-baseline.sql
# Bash
for f in ../supabase/migrations/0{57..71}_*.sql; do
  psql -X "$MINDSTACK_TEST_DATABASE_URL" -1 -v ON_ERROR_STOP=1 -f "$f" || exit 1
done
psql -X "$MINDSTACK_TEST_DATABASE_URL" -1 -v ON_ERROR_STOP=1 -f tests/fixture.sql
cargo test --workspace --locked -- --include-ignored
```

### 切换前仍需完成的工作

当前覆盖首页、博客列表和阅读页、搜索、作品列表与详情和打印页、Skills 与 GitHub 榜单、技能详情、画廊，以及对应的公开数据、RSS、站点地图和 robots.txt。这里没有把缺失的路由代理给原站。未实现路径会返回 404。

本轮增加登录、注册、验证、管理员登录、通知中心、积分商城和知屿今日任务，以及收藏、点赞、关注、积分、通知、手机配对同步、研究工作簿等接口。真实 GitHub 授权和邮件投递仍需部署环境验证。

完整笔记编辑器、题库与练习、跨页面缓存和完整历史记录仍在原应用中。个人资料、编辑发布、后台管理、评论写入、商城后台、考试、研究工作台界面、个人介绍和联系表单等也未完成切换。阅读页的富文本扩展、用户交互、画廊灯箱及图表与原版存在差异。本目录尚未接管生产流量，完整回归和会话迁移前应继续保留现有入口。
