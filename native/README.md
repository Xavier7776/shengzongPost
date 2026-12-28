# MindStack 原生 Rust 服务

本目录是独立的 Axum 服务与浏览器 WebAssembly 工作区。两端复用上层 `rust/` 的排课以外的公共逻辑、界面树和接口规则。页面由 Maud 生成，浏览器事件通过 web-sys 绑定。构建和启动均不需要 Node、Next.js 或 React。浏览器仍需运行 wasm-bindgen 生成的 JavaScript 加载器。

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

主连接设置只读模式，建议另配只读数据库账号。唯一写入口为可选的画廊点赞。需要显式提供 `MINDSTACK_LIKES_DATABASE_URL`、精确匹配浏览器来源的 `MINDSTACK_ORIGIN` 和服务端 `AUTH_RATE_LIMIT_SECRET`。写入用户仅需要画廊点赞和限流表的相关权限。未启用时点赞请求返回 503。限流按直连 IP 计数，未接入受信代理，不能直接部署到共享反向代理后面。请勿将数据库 URL 或密钥写入前端或版本库。

### 验证

```sh
cargo fmt --all --check
cargo test --workspace --locked
```

数据库集成测试使用一次性空 PostgreSQL 17 数据库，使用支持 `\restrict` 的 psql。以下操作仅针对新建测试库，和运行时数据库分开。测试数据含未发布文章、停用项目、待审评论和榜单。

```sh
psql -X "$MINDSTACK_TEST_DATABASE_URL" -1 -v ON_ERROR_STOP=1 -f ../docs/data/neon-public-baseline.sql
psql -X "$MINDSTACK_TEST_DATABASE_URL" -1 -v ON_ERROR_STOP=1 -f tests/fixture.sql
cargo test --workspace --locked -- --include-ignored
```

### 切换前仍需完成的工作

当前覆盖首页、博客列表和阅读页、搜索、作品列表与详情和打印页、Skills 与 GitHub 榜单、技能详情、画廊，以及对应的公开数据、RSS、站点地图和 robots.txt。这里没有把缺失的路由代理给原站。未实现路径会返回 404。

登录与账户、知屿私有工作区、编辑发布、管理后台、社区、商店、考试、研究工作台、个人介绍和联系表单等仍在原应用中。阅读页的富文本扩展、用户交互、画廊灯箱及图表与原版存在差异。本目录尚未接管生产流量，完整回归和会话迁移前应继续保留现有入口。
