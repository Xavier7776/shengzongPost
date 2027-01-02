use super::*;

pub async fn work(State(pool): State<PgPool>) -> Result<Html<String>> {
    let projects = data::list(&pool, "getEnabledProjects").await?;
    let projects = rows(&projects);
    page(
        "/work",
        "个人项目 - MindStack",
        html! {
            section class="ms-work-hero" data-home-spot="" {
                div class="ms-work-hero-grid" {
                    div {
                        p class="ms-work-eyebrow" { "ENGINEERING PORTFOLIO · MINDSTACK" }
                        h1 class="ms-work-title" {
                            "工程作品集" span class="ms-work-dot" aria-hidden="true" {}
                        }
                        p class="ms-work-lead" {
                            "我是 " strong { "Xavier" } "，专注于 "
                            span { "AI Agent 工程" } "。我构建 "
                            span { "Agentic RAG 系统" } "，探索"
                            span { "多智能体协作" } "与" span { "长期记忆架构" } "。"
                        }
                        div class="ms-work-actions" {
                            a href="https://github.com/Xavier7776" target="_blank"
                                rel="noopener noreferrer" data-magnetic="" class="ms-hero-primary" {
                                (icon("github", "w-4 h-4")) "GitHub 主页"
                            }
                            a href="mailto:leonidasholya@gmail.com" class="ms-hero-secondary" {
                                (icon("mail", "w-4 h-4")) "联系我"
                            }
                        }
                    }
                    div class="ms-work-abilities" { (abilities()) }
                }
            }
            (marquee(projects))
            (accordion(projects))
            section class="ms-work-section" {
                div class="ms-work-container" {
                    div class="ms-work-sec-head" {
                        div {
                            p class="ms-work-eyebrow" { "SELECTED WORKS" }
                            h2 class="ms-home-heading" { "代表作品" }
                        }
                        span data-work-count="" aria-live="polite" {
                            "共 " (projects.len()) " 个项目"
                        }
                    }
                    div class="ms-work-filters" data-work-filters="" role="group"
                        aria-label="按技术栈筛选" {
                        button type="button" class="ms-work-filter-btn"
                            data-work-filter="all" aria-pressed="true" { "全部" }
                        @let filters = technologies(projects)
                            .filter(|t| !t.eq_ignore_ascii_case("all"));
                        @for t in filters.take(8) {
                            button type="button" class="ms-work-filter-btn"
                                data-work-filter=(t.to_lowercase()) aria-pressed="false" { (t) }
                        }
                    }
                    div class="ms-work-list" data-home-spot="" {
                        @for (i, p) in projects.iter().enumerate() {
                            (card(p, i))
                        }
                    }
                }
            }
            section class="ms-work-section" {
                div class="ms-work-container" {
                    div class="ms-work-cta-box" data-scroll-reveal="rise" {
                        h2 { "想了解更多细节？" }
                        p { "欢迎浏览我的技术博客，了解项目背后的设计取舍，或联系我聊聊合作。" }
                        div class="ms-work-actions" {
                            a href="/blog" class="ms-hero-secondary" {
                                "浏览博客" (icon("arrow-right", "w-4 h-4"))
                            }
                            a href="/projects#contact" class="ms-hero-primary" {
                                (icon("send", "w-4 h-4")) "开始合作"
                            }
                        }
                    }
                }
            }
        },
    )
}

fn abilities() -> Markup {
    let items = [
        (
            "code-xml",
            "全栈与原生架构",
            "Rust / Axum / WebAssembly / PostgreSQL",
        ),
        (
            "sparkles",
            "AI Agent 工程",
            "多智能体编排 / 长期记忆 / 工具调用",
        ),
        (
            "rocket",
            "性能与交互体验",
            "纯原生 SSR / Wasm 动效 / 零运行时依赖",
        ),
    ];
    html! {
        @for (symbol, title, desc) in items {
            div class="ms-spot-card ms-work-ability" data-scroll-reveal="" {
                div class="ms-spot-inner" {
                    span class="ms-work-icon" { (icon(symbol, "w-5 h-5")) }
                    div {
                        strong { (title) }
                        p { (desc) }
                    }
                }
            }
        }
    }
}

fn stack_items(p: &Value) -> impl Iterator<Item = &str> {
    rows(&p["tech_stack"])
        .iter()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|item| !item.is_empty())
}

fn technologies(projects: &[Value]) -> impl Iterator<Item = &str> {
    let mut seen = std::collections::HashSet::new();
    projects
        .iter()
        .flat_map(stack_items)
        .filter(move |item| seen.insert(item.to_lowercase()))
}

fn marquee(projects: &[Value]) -> Markup {
    let stack: Vec<_> = technologies(projects).collect();
    html! {
        @if stack.len() >= 4 {
            div class="ms-home-ribbon ms-work-ribbon" {
                div class="ms-marquee ms-edge-fade" aria-label="常用技术栈" {
                    div class="ms-marquee-track" {
                        @for copy in 0..2 {
                            @let hidden = (copy == 1).then_some("true");
                            div class="ms-marquee-group" aria-hidden=[hidden] {
                                @for (i, item) in stack.iter().enumerate() {
                                    @if i % 2 == 0 {
                                        span class="ms-ribbon-outline" { (item) }
                                    } @else {
                                        span class="ms-ribbon-pill" { i {} (item) }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn picture(p: &Value, sizes: &str, amplitude: u8) -> Markup {
    let cover = media(field(p, "cover_image"));
    html! {
        @if !cover.is_empty() {
            picture {
                @if let Some(set) = COVERS.get().and_then(|m| m.get(cover)) {
                    source type="image/avif" sizes=(sizes) srcset=(set);
                }
                img src=(cover) alt=(field(p, "name")) loading="lazy"
                    data-scroll-parallax=(amplitude);
            }
        } @else {
            span class="ms-work-cover-name" { (field(p, "name")) }
        }
    }
}

fn accordion(projects: &[Value]) -> Markup {
    let featured: Vec<&Value> = projects
        .iter()
        .filter(|p| !media(field(p, "cover_image")).is_empty())
        .take(5)
        .collect();
    html! {
        @if featured.len() >= 3 {
            div class="ms-home-showcase ms-work-showcase" {
                div class="ms-work-container" {
                    div class="ms-home-accordion" data-scroll-unfold="" aria-label="精选项目手风琴" {
                        @for (i, p) in featured.iter().enumerate() {
                            @let href = format!("/work/{}", segment(field(p, "slug")));
                            @let class = if i == 0 {
                                "ms-home-slice is-active"
                            } else {
                                "ms-home-slice"
                            };
                            a href=(href) class=(class) {
                                (picture(p, "(max-width: 767px) 80vw, 55vw", 24))
                                div class="ms-home-slice-text" {
                                    div class="ms-home-slice-meta" {
                                        span class="ms-home-slice-index" {
                                            (format!("{:02}", i + 1))
                                        }
                                        span class="ms-home-slice-tag" { (field(p, "year")) }
                                    }
                                    strong { (field(p, "name")) }
                                    p { (field(p, "tagline")) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn card(p: &Value, i: usize) -> Markup {
    let href = format!("/work/{}", segment(field(p, "slug")));
    let stack_attr = stack_items(p)
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join("|");
    let class = if i % 2 == 1 {
        "ms-spot-card ms-work-card is-flip"
    } else {
        "ms-spot-card ms-work-card"
    };
    html! {
        article class=(class) data-work-item="" data-stack=(stack_attr) data-scroll-reveal="" {
            div class="ms-spot-inner ms-work-card-inner" {
                a href=(&href) class="ms-work-cover" aria-label=(field(p, "name")) {
                    (picture(p, "(max-width: 1023px) 100vw, 50vw", 22))
                    @if !field(p, "year").is_empty() {
                        span class="ms-work-year" { (field(p, "year")) }
                    }
                    span class="ms-work-cover-overlay" {
                        span { "查看详情" (icon("arrow-right", "w-4 h-4")) }
                    }
                }
                div {
                    span class="ms-work-idx" { (format!("{:02}", i + 1)) }
                    a href=(&href) {
                        h3 class="ms-work-name" { (field(p, "name")) }
                        p class="ms-work-tagline" { (field(p, "tagline")) }
                        p class="ms-work-desc" { (field(p, "description")) }
                    }
                    (tags(p, true))
                    div class="ms-work-card-actions" {
                        a href=(&href) class="ms-hero-primary" {
                            "查看详情" (icon("arrow-right", "w-4 h-4"))
                        }
                        (links(p, true))
                    }
                }
            }
        }
    }
}

fn tags(p: &Value, card: bool) -> Markup {
    let tech: Vec<_> = stack_items(p).collect();
    html! {
        @if !tech.is_empty() {
            @if !card {
                h2 { (icon("layers", "w-4 h-4")) "技术栈" }
            }
            div class="ms-work-tags" {
                @for item in tech.iter().take(if card { 3 } else { tech.len() }) {
                    span class="ms-work-tag" { (item) }
                }
                @if card && tech.len() > 3 {
                    @let href = format!("/work/{}", segment(field(p, "slug")));
                    a href=(href) class="ms-work-tag ms-work-tag-more" { "+" (tech.len() - 3) }
                }
            }
        }
    }
}

fn links(p: &Value, card: bool) -> Markup {
    let github = if card { "源码" } else { "GitHub" };
    let links = [
        ("demo_url", "在线预览", "external-link"),
        ("github_url", github, "github"),
    ];
    html! {
        @for (key, label, symbol) in links {
            @let url = media(field(p, key));
            @if !url.is_empty() {
                a href=(url) target="_blank" rel="noopener noreferrer" class="ms-hero-secondary" {
                    (icon(symbol, "w-4 h-4")) (label)
                }
            }
        }
    }
}

async fn load(pool: &PgPool, slug: &str) -> Result<Value> {
    sqlx::query_scalar("SELECT to_jsonb(p) FROM projects p WHERE enabled AND slug=$1")
        .bind(slug)
        .fetch_optional(pool)
        .await?
        .ok_or_else(missing)
}
pub async fn project(
    State(pool): State<PgPool>,
    Param(slug): Param<String>,
) -> Result<Html<String>> {
    let p = load(&pool, &slug).await?;
    let name = field(&p, "name");
    let body = field(&p, "content").trim();
    let path = format!("/work/{}", segment(&slug));
    let mut files = rows(&p["attachments"]).to_vec();
    if !body.is_empty() || asset::markdown(&p).is_some() {
        let stem = asset::markdown(&p)
            .map(|file| field(file, "filename"))
            .map(|name| &name[..name.len() - 3])
            .unwrap_or(name);
        files.insert(
            0,
            json!({"url":format!("{path}/pdf"),"filename":format!("{stem}.pdf")}),
        );
    }
    let suggestions = related::related(&pool, &p, true)
        .await
        .unwrap_or_else(|_| empty());
    detail(
        &path,
        &format!("{name} - MindStack"),
        html! {
            div class="ms-work-detail min-h-screen ms-dvh" {
                div id="progress" aria-hidden="true"
                    class="fixed top-0 left-0 w-full h-1 origin-left z-50"
                    style="transform:scaleX(0)" {}
                header class="ms-work-detail-hero max-w-4xl mx-auto px-6 pt-28 pb-12" {
                    div class="ms-work-detail-panel" data-scroll-reveal="head" {
                        div class="ms-work-detail-nav" {
                            a href="/work" {
                                (icon("arrow-left", "w-4 h-4")) "返回作品集"
                            }
                            div { (links(&p, false)) }
                        }
                        @if !field(&p, "year").is_empty() {
                            span class="ms-work-year" {
                                (icon("calendar", "w-4 h-4")) (field(&p, "year"))
                            }
                        }
                        h1 { (name) }
                        @if !field(&p, "tagline").is_empty() {
                            p class="ms-work-tagline" { (field(&p, "tagline")) }
                        }
                        @if !field(&p, "description").is_empty() {
                            p class="ms-work-desc" { (field(&p, "description")) }
                        }
                        @if !rows(&p["highlights"]).is_empty() {
                            div class="ms-work-highlights" {
                                h2 { "核心亮点" }
                                ul {
                                    @for item in rows(&p["highlights"]) {
                                        li {
                                            (icon("circle-check-big", "w-4 h-4"))
                                            div class="prose-inline" {
                                                @let text = item.as_str().unwrap_or_default();
                                                (content::render(text, true))
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        (tags(&p, false))
                    }
                }
                @if !body.is_empty() || !files.is_empty() {
                    div class="max-w-4xl mx-auto px-6 pb-20" {
                        aside hidden id="work-toc"
                            class="hidden xl:block fixed top-32 right-8 w-56 z-30" {
                            h3 { "目录" }
                            nav class="space-y-1.5 border-l max-h-[60vh] overflow-y-auto" {}
                        }
                        article class="prose max-w-none" { (content::render(body, true)) }
                        @if !files.is_empty() {
                            div class="ms-work-attachments" { (content::attachments(&files)) }
                        }
                    }
                }
                div class="max-w-4xl mx-auto px-6 pb-16" { (suggestions) }
                div class="ms-work-detail-bottom" {
                    div class="max-w-4xl mx-auto px-6" {
                        a href="/work" { (icon("arrow-left", "w-4 h-4")) "返回作品集" }
                        a href="/projects" { "关于我" (icon("arrow-right", "w-4 h-4")) }
                    }
                }
            }
        },
        &p,
    )
}

pub async fn print(State(pool): State<PgPool>, Param(slug): Param<String>) -> Result<Html<String>> {
    let p = load(&pool, &slug).await?;
    let content = asset::read(&p).await;
    let body = content
        .as_deref()
        .unwrap_or_else(|| field(&p, "content"))
        .trim();
    if body.is_empty() {
        return Err(missing());
    }
    let title = body
        .lines()
        .find_map(|s| s.strip_prefix("# "))
        .unwrap_or(field(&p, "name"));
    Ok(Html(html!{
        (maud::DOCTYPE) html lang="zh"{
            head{
                meta charset="utf-8";meta name="viewport" content="width=device-width, initial-scale=1";
                title{(title)}link rel="stylesheet" href=(asset_path("site.css"));link rel="stylesheet" href=(asset_path("fonts.css"));link rel="stylesheet" href=(asset_path("print.css"));
                script type="module" src=(asset_path("site.js")){}
            }
            body{(crate::layout::pointer_glow())div class="pdf-page-body"{
                div class="toolbar"{
                    div class="toolbar-left"{(icon("file-text","w-5 h-5 text-blue-600"))div{p class="toolbar-title"{(title)}p class="toolbar-hint"{"PDF 预览 · 点击右侧按钮打印或另存为 PDF"}}}
                    div class="toolbar-right"{
                        div class="font-size-controls" title="调节正文字号"{
                            button class="font-size-btn" data-action="shrink" aria-label="缩小字号"{(icon("minus","w-3 h-3"))span style="font-size:12px"{"A"}}
                            span class="font-size-value"{"16"}
                            button class="font-size-btn" data-action="grow" aria-label="放大字号"{span style="font-size:15px"{"A"}(icon("plus","w-3 h-3"))}
                        }
                        button data-action="print" class="download-btn"{(icon("printer","w-4 h-4"))"打印"}
                    }
                }
                div class="tip-bar"{(icon("printer","w-3.5 h-3.5 flex-shrink-0"))span{"点击「打印」后，在弹出的打印对话框中将" strong{"「目标」"}"选择为" strong{"「另存为 PDF」"}"，然后点击保存即可。"}}
                div class="content-layout"{
                    aside hidden id="print-toc" class="toc-sidebar"{p class="toc-title"{"目录"}nav class="toc-nav"{}}
                    div class="print-root"{div class="print-body" style="font-size:16px"{(content::render(body,true))}}
                }
                div class="print-footer"{span class="print-footer-title"{(title)}span class="print-footer-date"{(chrono::Utc::now().date_naive())}}
            }}
        }
    }.into_string()))
}
