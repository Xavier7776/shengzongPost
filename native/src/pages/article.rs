use super::*;
pub async fn article(
    State(pool): State<PgPool>,
    Param(slug): Param<String>,
) -> Result<Html<String>> {
    let p = data::post(&pool, &slug).await?;
    let title = field(&p, "title");
    let stats = data::stats(&p)?;
    let mut words = Vec::<String>::new();
    for ch in title.chars() {
        if let Some(last) = words.last_mut()
            && !ch.is_whitespace()
            && !last.ends_with(char::is_whitespace)
        {
            last.push(ch)
        } else {
            words.push(ch.to_string())
        }
    }
    let header = view(
        "ui.header",
        json!({
            "title": title,
            "words": words,
            "excerpt": p["excerpt"],
            "created": p["created_at"],
            "id": p["author_id"],
            "author": p["author_name"],
            "minutes": stats["minutes"],
            "totalWords": stats["totalWords"],
            "practiceMinutes": stats["practiceMinutes"],
        }),
        |key| {
            if key == "actions" {
                html! {
                    button type="button" class="reader-bookmark" data-action="bookmark"
                        data-slug=(slug) aria-label="收藏文章" title="收藏文章" {
                        (icon("bookmark", "w-5 h-5"))
                    }
                }
            } else {
                settings()
            }
        },
    )?;
    let adjacent: Value = sqlx::query_scalar(
        "SELECT to_jsonb(c) FROM (
            SELECT slug,
                lag(jsonb_build_object('title',title,'slug',slug,'created_at',created_at))
                    OVER w AS prev,
                lead(jsonb_build_object('title',title,'slug',slug,'created_at',created_at))
                    OVER w AS next
            FROM posts WHERE published WINDOW w AS (ORDER BY created_at,id)) c WHERE slug=$1",
    )
    .bind(&slug)
    .fetch_one(&pool)
    .await?;
    let nav = view("ui.adjacent", adjacent.clone(), |key| {
        let name = if key == "left" {
            "chevron-left"
        } else {
            "chevron-right"
        };
        icon(name, "ms-article-chevron")
    })?;
    let comments = data::comments(&pool, &slug).await?;
    let suggestions = related::related(&pool, &p, false)
        .await
        .unwrap_or_else(|_| empty());
    let discussion = view("ui.discussion", Value::Null, |slot| match slot {
        "navigation" => nav.clone(),
        "related" => suggestions.clone(),
        "actions" => html! {
            div class="ms-article-actions" data-scroll-reveal="rise" {
                @for (key, symbol, label) in [
                    ("like", "thumbs-up", "赞"),
                    ("dislike", "thumbs-down", "踩"),
                ] {
                    button data-social=(key) aria-label=(label) aria-pressed="false"
                        class="ms-spark-host ms-article-action-btn" {
                        (icon(symbol, "w-4 h-4")) span { "0" }
                    }
                }
                div class="flex-1" { span id="social-status" role="status" {} }
                button data-action="bookmark" data-slug=(slug)
                    class="ms-spark-host ms-article-action-btn" {
                    (icon("bookmark", "w-4 h-4")) span { "收藏" }
                }
            }
        },
        "share" => html! {
            div class="ms-article-share" {
                @for (kind, symbol, label) in [
                    ("copy", "link-2", "复制链接"),
                    ("weibo", "weibo", "微博"),
                    ("twitter", "twitter-share", "Twitter"),
                    ("wechat", "wechat", "微信"),
                ] {
                    button data-share=(kind) {
                        (icon(symbol, "w-3.5 h-3.5"))
                        @if kind == "copy" { span { (label) } } @else { (label) }
                    }
                }
            }
            div role="dialog" aria-label="微信分享" id="share-code" hidden
                class="ms-article-dialog" {
                div class="ms-nested-dialog" {
                    div class="ms-article-dialog-head" {
                        h3 { "微信分享" }
                        button data-close-share="" aria-label="关闭" class="ms-hit-target" {
                            (icon("x", "w-5 h-5"))
                        }
                    }
                    div class="ms-article-qr" {
                        svg data-qr="" role="img" aria-label="文章二维码" width="180" height="180" {
                            path fill="#000" shape-rendering="crispEdges" {}
                        }
                    }
                    p { "用微信扫一扫分享" }
                }
            }
        },
        "comments" => html! {
            section id="comments" data-article=(slug) class="ms-article-comments"
                data-home-spot="" {
                h2 {
                    (icon("message-circle", "w-5 h-5")) "评论"
                    span { "(" (rows(&comments).len()) ")" }
                }
                @for c in rows(&comments) {
                    @let name = field(c, "user_name");
                    @let avatar = media(field(c, "user_avatar"));
                    div class="ms-spot-card ms-article-comment" data-scroll-reveal="rise" {
                        div class="ms-spot-inner" {
                            a href=(format!("/profile/{}", c["user_id"]))
                                class="ms-article-avatar" {
                                @if !avatar.is_empty() {
                                    img src=(avatar) alt=(name);
                                } @else {
                                    (name.chars().take(1).collect::<String>().to_uppercase())
                                }
                            }
                            div {
                                strong { (name) } time { (date(c)) }
                                p { (field(c, "content")) }
                                div class="ms-comment-actions" {
                                    button data-reply=(c["id"]) class="ms-hit-target" {
                                        (icon("reply", "w-3 h-3")) "回复"
                                    }
                                    button aria-label="点赞" data-comment-like=(c["id"])
                                        class="ms-hit-target" {
                                        (icon("thumbs-up", "w-3 h-3"))
                                        @if c["likes"] != 0 { (c["likes"]) }
                                    }
                                }
                            }
                        }
                    }
                }
                div class="ms-article-comment-box" {
                    div id="comment-login" {
                        p { "登录后参与评论" }
                        a href=(format!("/login?callbackUrl={}", segment(&href(&p)))) {
                            "登录"
                        }
                        a href="/register" { "注册" }
                    }
                    form id="comment" hidden {
                        button type="button" hidden data-reply="" { "取消回复" }
                        textarea required maxlength="1000" name="content" rows="3"
                            aria-label="评论内容" placeholder="写下你的评论…" {}
                        button type="submit" { "发表评论" }
                        p role="status" {}
                    }
                }
            }
        },
        _ => empty(),
    })?;
    let learn = slug.starts_with("daily-learn-");
    let correction = format!(
        "mailto:1808571411@qq.com?subject={}&body={}",
        segment(&format!("文章勘误：{slug}")),
        segment(&format!(
            "文章：/blog/{slug}\n具体段落或数值：\n问题与原始来源：\n建议更正："
        ))
    );
    let edition = if learn {
        crate::admin::publication::article(&pool, &slug).await?
    } else {
        None
    };
    let clean = edition.unwrap_or_else(|| content::render(field(&p, "content"), false));
    let reader = view(
        "ui.reader",
        json!({"tag":p["tags"][0],"learn":learn,"correction":correction}),
        |k| match k {
            "header" => header.clone(),
            "arrow" => crate::layout::sized_icon("chevron-right", "", 13),
            "content" => {
                let url = |key: &str| {
                    adjacent[key]["slug"]
                        .as_str()
                        .map(|s| format!("/blog/{}", segment(s)))
                };
                html! {
                    div class="reader-content" data-prev=[url("prev")] data-next=[url("next")]
                        data-post=(&slug) data-title=(title) {
                        div class="post-content" { (clean.clone()) }
                    }
                    (content::attachments(rows(&p["attachments"])))
                }
            }
            "discussion" => discussion.clone(),
            _ => empty(),
        },
    )?;
    detail(&href(&p), &format!("{title} — MindStack."), reader, &p)
}

fn settings() -> Markup {
    html! {
        div class="reader-toolbar" {
            details class="reader-settings" {
                summary aria-label="阅读设置" {
                    span aria-hidden="true" { "Aa" } (icon("chevron-down", ""))
                }
                div class="reader-settings-panel" role="group" aria-label="阅读偏好" {
                    div class="reader-settings-title" { "阅读设置" }
                    div class="reader-font-controls" {
                        span { "字号" }
                        div {
                            button type="button" data-action="reader-smaller"
                                aria-label="缩小字号" {
                                svg width="15" height="15" viewBox="0 0 24 24"
                                    stroke="currentColor" stroke-width="2" stroke-linecap="round" {
                                    path d="M5 12h14" {}
                                }
                            }
                            output { "16px" }
                            button type="button" data-action="reader-larger"
                                aria-label="放大字号" { (icon("plus", "")) }
                        }
                    }
                    p class="reader-settings-label" { "阅读模式" }
                    div class="reader-mode-controls" {
                        @for (key, label, name) in [
                            ("dark", "深色", "moon"),
                            ("sepia", "护眼", "book-open"),
                            ("default", "浅色", "sun"),
                        ] {
                            button type="button" data-action=(format!("reader-{key}"))
                                aria-label=(format!("{label}模式"))
                                aria-pressed=(if key == "dark" { "true" } else { "false" }) {
                                (icon(name, "")) span { (label) }
                            }
                        }
                    }
                }
            }
        }
    }
}
