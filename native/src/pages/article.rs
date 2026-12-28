use super::*;
pub async fn article(
    State(pool): State<PgPool>,
    Param(slug): Param<String>,
) -> Result<Html<String>> {
    let p = data::post(&pool, &slug).await?;
    let title = field(&p, "title");
    let stats = data::stats(&p)?;
    let words: Vec<_> = title.split_inclusive(char::is_whitespace).collect();
    let header = view(
        "ui.header",
        json!({"title":title,"words":words,"excerpt":p["excerpt"],"created":p["created_at"],"id":p["author_id"],"author":p["author_name"],"minutes":stats["minutes"],"totalWords":stats["totalWords"],"practiceMinutes":stats["practiceMinutes"]}),
        |key| {
            if key == "actions" {
                html! {
                    button type="button" class="reader-bookmark" data-action="bookmark" data-slug=(slug) aria-label="收藏文章" title="收藏文章"{(icon("bookmark","w-5 h-5"))}
                }
            } else {
                settings()
            }
        },
    )?;
    let adjacent:Value=sqlx::query_scalar("SELECT to_jsonb(c) FROM (
        SELECT slug,lag(jsonb_build_object('title',title,'slug',slug,'created_at',created_at)) OVER w AS prev,
        lead(jsonb_build_object('title',title,'slug',slug,'created_at',created_at)) OVER w AS next
        FROM posts WHERE published WINDOW w AS (ORDER BY created_at,id)) c WHERE slug=$1")
        .bind(&slug).fetch_one(&pool).await?;
    let nav = view("ui.adjacent", adjacent.clone(), |key| {
        icon(
            if key == "left" {
                "arrow-left"
            } else {
                "arrow-right"
            },
            "w-5 h-5 text-gray-400",
        )
    })?;
    let comments = data::comments(&pool, &slug).await?;
    let discussion = view("ui.discussion", Value::Null, |slot| match slot {
        "navigation" => nav.clone(),
        "comments" => html! {section id="comments" data-article=(slug){
            h2 class="text-lg font-black mb-6"{"评论 ("(rows(&comments).len())")"}
            @for c in rows(&comments){article class="py-4 border-b border-gray-100"{strong{(field(c,"user_name"))} p class="text-sm text-gray-600"{(field(c,"content"))}button type="button" class="mt-2 text-gray-400 hover:text-blue-600 text-xs font-bold" data-comment-like=(c["id"]){"赞 · "(c["likes"])}}}
            a id="comment-login" href="/login" class="text-sm text-blue-600"{"登录后发表评论"}
            form id="comment" hidden class="mt-4"{textarea required maxlength="1000" name="content" rows="3" class="rounded-xl px-4 py-3 w-full border mb-2" placeholder="写下你的评论…"{}
            button type="submit" class="px-4 py-2 bg-blue-600 text-white rounded-xl text-sm font-bold"{"发表评论"}p role="status" class="mt-2 text-sm"{}}
        }},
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
            "arrow" => icon("chevron-right", "size-4"),
            "content" => {
                html! {div class="reader-content" data-prev=[adjacent["prev"]["slug"].as_str().map(|s|format!("/blog/{}",segment(s)))] data-next=[adjacent["next"]["slug"].as_str().map(|s|format!("/blog/{}",segment(s)))] data-post=(&slug) data-title=(title){div class="post-content"{(clean.clone())}}(content::attachments(rows(&p["attachments"])))}
            }
            "discussion" => discussion.clone(),
            _ => empty(),
        },
    )?;
    page(&href(&p), &format!("{title} — MindStack."), reader)
}
fn settings() -> Markup {
    html! {div class="reader-toolbar"{
        details class="reader-settings"{
            summary aria-label="阅读设置"{span aria-hidden="true"{"Aa"}(icon("chevron-down",""))}
            div class="reader-settings-panel" role="group" aria-label="阅读偏好"{
                div class="reader-settings-title"{"阅读设置"}
                div class="reader-font-controls"{span{"字号"} div{
                    button type="button" data-action="reader-smaller" aria-label="缩小字号"{svg width="15" height="15" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2" stroke-linecap="round"{path d="M5 12h14"{}}}
                    output{"16px"}
                    button type="button" data-action="reader-larger" aria-label="放大字号"{(icon("plus",""))}
                }}
                p class="reader-settings-label"{"阅读模式"}
                div class="reader-mode-controls"{
                    @for (key,label,name) in [("default","默认","sun"),("sepia","护眼","book-open"),("dark","深色","moon")]{
                        button type="button" data-action=(format!("reader-{key}")) aria-label=(format!("{label}模式")) aria-pressed=(if key=="default"{"true"}else{"false"}){
                            (icon(name,""))span{(label)}
                        }
                    }
                }
            }
        }
    }}
}
