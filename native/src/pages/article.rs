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
                "chevron-left"
            } else {
                "chevron-right"
            },
            if key == "left" {
                "w-5 h-5 text-gray-400 group-hover:text-blue-600 group-hover:-translate-x-1 transition-all mt-0.5 flex-shrink-0"
            } else {
                "w-5 h-5 text-gray-400 group-hover:text-blue-600 group-hover:translate-x-1 transition-all mt-0.5 flex-shrink-0"
            },
        )
    })?;
    let comments = data::comments(&pool, &slug).await?;
    let suggestions = related::related(&pool, &p, false)
        .await
        .unwrap_or_else(|_| empty());
    let discussion = view("ui.discussion", Value::Null, |slot| match slot {
        "navigation" => nav.clone(),
        "related" => suggestions.clone(),
        "actions" => html! {
            div class="flex items-center gap-3 my-10 py-6 border-t border-b border-gray-100"{
                @for (key,symbol,label,hover) in [("like","thumbs-up","赞","hover:bg-blue-50 hover:text-blue-600"),("dislike","thumbs-down","踩","hover:bg-red-50 hover:text-red-500")]{
                    button data-social=(key) aria-label=(label) aria-pressed="false" class=(format!("ms-spark-host flex items-center gap-2 px-4 py-2.5 rounded-xl text-sm font-bold transition-all duration-200 bg-gray-100 text-gray-500 {hover}")){
                        (icon(symbol,"w-4 h-4"))span{"0"}
                    }
                }
                div class="flex-1"{span id="social-status" role="status"{}}
                button data-action="bookmark" data-slug=(slug) class="ms-spark-host flex items-center gap-2 px-4 py-2.5 rounded-xl text-sm font-bold transition-all duration-200 bg-gray-100 text-gray-500 hover:bg-amber-50 hover:text-amber-500"{
                    (icon("bookmark","w-4 h-4"))span{"收藏"}
                }
            }
        },
        "share" => html! {
            div class="flex items-center gap-3 my-6 flex-wrap"{
                @for (kind,symbol,label) in [("copy","link-2","复制链接"),("weibo","weibo","微博"),("twitter","twitter-share","Twitter"),("wechat","wechat","微信")]{
                    button data-share=(kind){(icon(symbol,"w-3.5 h-3.5"))@if kind=="copy"{span{(label)}}@else{(label)}}
                }
            }
            div role="dialog" aria-label="微信分享" id="share-code" hidden class="fixed inset-0 z-[100] flex items-center justify-center p-6" style="background-color:rgba(0,0,0,0.5)"{
                div class="bg-white ms-nested-dialog p-8 flex flex-col items-center gap-4 shadow-2xl"{
                    div class="flex items-center justify-between w-full"{
                        h3 class="text-lg font-black text-gray-900"{"微信分享"}
                        button data-close-share="" aria-label="关闭" class="ms-hit-target text-gray-400 hover:text-gray-700 transition-colors"{(icon("x","w-5 h-5"))}
                    }
                    div class="bg-white p-4 rounded-xl border border-gray-100"{svg data-qr="" role="img" aria-label="文章二维码" width="180" height="180"{path fill="#000" shape-rendering="crispEdges"{}}}
                    p class="text-sm text-gray-500"{"用微信扫一扫分享"}
                }
            }
        },
        "comments" => {
            html! {section id="comments" data-article=(slug) class="mt-20 pt-12 border-t border-gray-100"{
                h2 class="flex items-center gap-2 text-lg font-black tracking-tight text-gray-900 mb-8"{(icon("message-circle","w-5 h-5 text-blue-500"))"评论" span class="text-sm font-bold text-gray-400"{"("(rows(&comments).len())")"}}
                div class="space-y-6 mb-10"{
                    @for c in rows(&comments){
                        @let name=field(c,"user_name");
                        @let avatar=media(field(c,"user_avatar"));
                        div class="flex gap-3 group"{
                            a href=(format!("/profile/{}",c["user_id"])) class="flex-shrink-0 w-9 h-9 rounded-full overflow-hidden cursor-pointer hover:ring-2 hover:ring-blue-400 hover:ring-offset-1 transition-all bg-blue-100 flex items-center justify-center"{
                                @if !avatar.is_empty(){img src=(avatar) class="w-full h-full object-cover" alt=(name);}
                                @else{span class="text-blue-600 text-xs font-black"{(name.chars().take(1).collect::<String>().to_uppercase())}}
                            }
                            div class="flex-1 min-w-0"{
                                div class="flex items-center gap-2 flex-wrap mb-1"{span class="text-sm font-black text-gray-900"{(name)}time class="text-xs text-gray-400 font-mono"{(date(c))}}
                                p class="text-sm text-gray-600 leading-relaxed whitespace-pre-wrap"{(field(c,"content"))}
                                div class="mt-2 flex items-center gap-3 ms-comment-actions"{
                                    button data-reply=(c["id"]) class="ms-hit-target flex items-center gap-1 text-xs text-gray-400 hover:text-blue-600 font-bold opacity-0 group-hover:opacity-100 transition-all duration-150"{(icon("reply","w-3 h-3"))"回复"}
                                    button aria-label="点赞" data-comment-like=(c["id"]) class=(format!("ms-hit-target flex items-center gap-1 text-xs font-bold transition-all duration-150 text-gray-400 hover:text-blue-600 {}",if c["likes"]==0{"opacity-0 group-hover:opacity-100"}else{""})){(icon("thumbs-up","w-3 h-3"))@if c["likes"]!=0{(c["likes"])}}
                                }
                            }
                        }
                    }
                }
                div class="bg-gray-50 rounded-2xl p-5"{
                    div id="comment-login" class="text-center py-4 space-y-3"{
                        p class="text-sm text-gray-500"{"登录后参与评论"}
                        div class="flex items-center justify-center gap-3"{
                            a href=(format!("/login?callbackUrl={}",segment(&href(&p)))) class="px-5 py-2 bg-blue-600 hover:bg-blue-700 text-white text-sm font-bold rounded-xl transition-colors"{"登录"}
                            a href="/register" class="px-5 py-2 bg-gray-100 hover:bg-gray-200 text-gray-600 text-sm font-bold rounded-xl transition-colors"{"注册"}
                        }
                    }
                    form id="comment" hidden {
                        button type="button" hidden data-reply="" class="text-sm text-blue-600"{"取消回复"}
                        textarea required maxlength="1000" name="content" rows="3" class="rounded-xl px-4 py-3 w-full border mb-2" placeholder="写下你的评论…"{}
                        button type="submit" class="px-4 py-2 bg-blue-600 text-white rounded-xl text-sm font-bold"{"发表评论"}p role="status" class="mt-2 text-sm"{}
                    }
                }
            }}
        }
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
                html! {div class="reader-content" data-prev=[adjacent["prev"]["slug"].as_str().map(|s|format!("/blog/{}",segment(s)))] data-next=[adjacent["next"]["slug"].as_str().map(|s|format!("/blog/{}",segment(s)))] data-post=(&slug) data-title=(title){div class="post-content"{(clean.clone())}}(content::attachments(rows(&p["attachments"])))}
            }
            "discussion" => discussion.clone(),
            _ => empty(),
        },
    )?;
    detail(&href(&p), &format!("{title} — MindStack."), reader, &p)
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
