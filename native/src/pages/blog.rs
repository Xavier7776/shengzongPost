use super::*;

fn tag_link(t: &Value) -> String {
    format!("/blog?tag={}", segment(field(t, "tag")))
}

fn side(tags: &[Value]) -> Markup {
    html! {
        aside class="ms-blog-stack" {
            section class="ms-spot-card ms-blog-lab" data-scroll-reveal="rise" {
                div class="ms-spot-inner" {
                    h2 { "看得见的算法" }
                    a href="/labs/drone.html" {
                        strong { "无人机送货" (icon("arrow-right", "ms-blog-arrow")) }
                        "交换两次送货顺序，能把 12 公里缩短到 9 公里吗？点开地图试一试。"
                    }
                    a href="https://afdian.com/a/VibeAlgoLab" target="_blank"
                        rel="noopener noreferrer" { "我的爱发电主页" }
                }
            }
            @if !tags.is_empty() {
                section class="ms-spot-card ms-blog-panel" data-scroll-reveal="rise" {
                    div class="ms-spot-inner" {
                        div class="ms-blog-panel-head" {
                            h2 { (icon("layers", "")) "分类导航" }
                        }
                        ul {
                            @for t in tags.iter().take(8) {
                                li {
                                    a href=(tag_link(t)) class="ms-blog-cat-row" {
                                        (field(t, "tag")) span { (t["count"]) }
                                    }
                                }
                            }
                        }
                    }
                }
                section class="ms-spot-card ms-blog-panel" data-scroll-reveal="rise" {
                    div class="ms-spot-inner" {
                        div class="ms-blog-panel-head" {
                            h2 { (icon("hash", "")) "标签云" }
                        }
                        div class="ms-blog-tags" {
                            @for t in tags.iter().take(16) {
                                a href=(tag_link(t)) class="ms-blog-tag-pill" {
                                    (field(t, "tag")) span { (t["count"]) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn thumb(p: &Value) -> Markup {
    let cover = media(field(p, "cover_image"));
    html! {
        div class="ms-blog-thumb" {
            @if !cover.is_empty() {
                img src=(cover) alt="" loading="lazy" decoding="async";
            } @else {
                (icon("file-text", ""))
            }
        }
    }
}

fn category(p: &Value) -> Markup {
    html! {
        @if let Some(t) = p["tags"][0].as_str() {
            span class="ms-blog-cat-badge" { (t) }
        }
    }
}

fn ranking(posts: &[Value], hot: bool, more: bool) -> Markup {
    html! {
        @if !posts.is_empty() {
            section class="ms-spot-card ms-blog-panel" data-scroll-reveal="rise" {
                div class="ms-spot-inner" {
                    div class="ms-blog-panel-head" {
                        @if hot {
                            h2 { (icon("flame", "")) "热门文章" }
                            span { "按累计浏览量" }
                        } @else {
                            h2 { (icon("file-text", "")) "最新文章" }
                            @if more {
                                a href="#all-posts" { "更多" (icon("chevron-right", "")) }
                            }
                        }
                    }
                    ul {
                        @for (i, p) in posts.iter().enumerate() {
                            li {
                                a href=(href(p)) data-slug=(field(p,"slug"))
                                    class="ms-blog-rank-row" data-hot[hot] {
                                    span class="ms-blog-rank-num" { (format!("{:02}", i + 1)) }
                                    (thumb(p))
                                    div {
                                        h3 { (field(p, "title")) }
                                        div class="ms-blog-meta" {
                                            @if hot { span { (date(p)) } }
                                            @else { (time_meta(p, false)) }
                                            (category(p))
                                        }
                                    }
                                    @if !hot { (icon("arrow-right", "ms-blog-arrow")) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn item(p: &Value, skip: bool) -> Markup {
    let recent = chrono::DateTime::parse_from_rfc3339(field(p, "created_at"))
        .is_ok_and(|dt| chrono::Utc::now().signed_duration_since(dt) < chrono::Duration::days(3));
    let words = format!(
        "{} {} {}",
        field(p, "title"),
        field(p, "excerpt"),
        rows(&p["tags"])
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" ")
    )
    .to_lowercase();
    html! {
        div data-filter=(words) data-slug=(field(p,"slug")) data-featured[skip] hidden[skip]
            class="ms-spot-card ms-blog-card" data-scroll-reveal="slide" {
            a href=(href(p)) class="ms-spot-inner" {
                (thumb(p))
                article {
                    div class="ms-blog-badges" {
                        (category(p))
                        @if recent { span class="ms-blog-new-badge" { "NEW" } }
                    }
                    h3 { (field(p, "title")) }
                    p { (field(p, "excerpt")) }
                    div class="ms-blog-meta" { (time_meta(p, false)) (author(p, true)) }
                }
            }
        }
    }
}

pub async fn blog(State(pool): State<PgPool>, RawQuery(q): RawQuery) -> Result<Html<String>> {
    let state = run("blog.filter", &routes::params(q))?;
    let number = state["page"].as_i64().unwrap_or(1);
    let tag = state["tag"].as_str();
    let mixed = number == 1 && tag.is_none();
    let (posts, tags, total, popular) = tokio::try_join!(
        data::posts(&pool, tag, Some(12), (number - 1) * 12, false),
        data::tags(&pool),
        async {
            Ok(sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM posts WHERE published AND ($1::text IS NULL OR $1=ANY(tags))",
            )
            .bind(tag)
            .fetch_one(&pool)
            .await?)
        },
        async {
            if mixed {
                data::posts(&pool, None, Some(8), 0, true).await
            } else {
                Ok(vec![])
            }
        }
    )?;
    let popular = popular
        .into_iter()
        .filter(|p| !posts.iter().take(3).any(|post| post["slug"] == p["slug"]))
        .take(5)
        .collect::<Vec<_>>();
    let pagination = if total > 12 {
        view(
            "ui.pagination",
            json!({"page":number,"total":(total+11)/12}),
            |k| {
                icon(
                    if k == "prev" {
                        "chevron-left"
                    } else {
                        "chevron-right"
                    },
                    "w-4 h-4",
                )
            },
        )?
    } else {
        empty()
    };
    let body = html! {
        div id="blog" data-mixed[mixed] data-tag[tag.is_some()] class="ms-blog-shell" {
            section class="ms-blog-hero" data-home-spot="" {
                p class="ms-blog-eyebrow" { "TECHNICAL JOURNAL · MINDSTACK" }
                h1 class="ms-blog-title" {
                    "技术随笔" span class="ms-blog-dot" aria-hidden="true" {}
                }
                div class="ms-blog-lead" {
                    p { "记录系统设计、算法与工程实践中的取舍。" }
                    span class="ms-blog-count-pill" { "共 " (total) " 篇深度随笔" }
                }
                div class="ms-blog-search" {
                    div class="ms-spot-card" {
                        div class="ms-spot-inner" {
                            (icon("search", ""))
                            input id="filter" type="text" aria-label="筛选当前页"
                                placeholder="筛选当前页标题、摘要或标签…";
                            button data-action="clear" aria-label="清空" hidden
                                class="ms-hit-target" { (icon("x", "")) }
                        }
                    }
                    div class="ms-blog-helper" {
                        span { "上方输入框仅筛选当前页" }
                        a id="global" href="/search" { "全站搜索 →" }
                    }
                }
                div id="filters" hidden[mixed] class="ms-blog-filters" {
                    div class="ms-blog-tags" {
                        (icon("tag", ""))
                        @if tag.is_some() {
                            a href="/blog" class="ms-blog-filter-chip" { "全部" }
                        }
                        @for t in tags.iter().take(10) {
                            @let selected = t["tag"].as_str() == tag;
                            a href=(if selected { "/blog".into() } else { tag_link(t) })
                                class="ms-blog-filter-chip"
                                aria-current=[selected.then_some("true")] {
                                (field(t, "tag"))
                            }
                        }
                    }
                    div class="ms-blog-sort" {
                        (icon("arrow-up-down", ""))
                        button data-action="sort" class="ms-blog-sort-btn" { "最新优先" }
                    }
                }
                p id="count" hidden[tag.is_none()] aria-live="polite" {
                    @if posts.is_empty() { "没有匹配的文章" }
                    @else { "找到 " (posts.len()) " 篇文章" }
                }
            }
            div id="empty" hidden[!posts.is_empty()||tag.is_none()] class="ms-blog-empty" {
                (icon("search", ""))
                p { "没有找到匹配的文章" }
                a href="/blog" { "清空筛选" }
            }
            @if posts.is_empty() && tag.is_none() {
                p class="ms-blog-empty" { "还没有文章，快去后台写一篇吧。" }
            }
            @if mixed && !posts.is_empty() {
                div id="mixed" data-home-spot="" {
                    div class="ms-blog-split" {
                        div class="ms-blog-stack" {
                            (ranking(&posts[..posts.len().min(3)], false, posts.len() > 3))
                            (ranking(&popular, true, false))
                        }
                        (side(&tags))
                    }
                    @if posts.len() > 3 {
                        div id="all-posts" class="ms-blog-panel-head" data-scroll-reveal="head" {
                            h2 { (icon("file-text", "")) "全部文章" }
                            span { "共 " (total) " 篇" }
                        }
                    }
                }
            }
            div id="items" data-home-spot="" {
                @for (i, p) in posts.iter().enumerate() {
                    (item(p, mixed && i < 3))
                }
            }
            div id="pagination" { (pagination) }
        }
    };
    page("/blog", "技术随笔 — MindStack.", body)
}
