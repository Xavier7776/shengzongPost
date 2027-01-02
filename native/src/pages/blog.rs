use super::*;
const SECTION: &str =
    "bg-white rounded-2xl border border-gray-100 shadow-sm overflow-hidden ms-surface";
const COLORS: [&str; 8] = [
    "bg-blue-50 text-blue-600 hover:bg-blue-100 border-blue-100",
    "bg-purple-50 text-purple-600 hover:bg-purple-100 border-purple-100",
    "bg-pink-50 text-pink-600 hover:bg-pink-100 border-pink-100",
    "bg-amber-50 text-amber-600 hover:bg-amber-100 border-amber-100",
    "bg-emerald-50 text-emerald-600 hover:bg-emerald-100 border-emerald-100",
    "bg-cyan-50 text-cyan-600 hover:bg-cyan-100 border-cyan-100",
    "bg-rose-50 text-rose-600 hover:bg-rose-100 border-rose-100",
    "bg-indigo-50 text-indigo-600 hover:bg-indigo-100 border-indigo-100",
];
fn tag_link(t: &Value) -> String {
    format!("/blog?tag={}", segment(field(t, "tag")))
}
fn side(tags: &[Value]) -> Markup {
    html! {aside class="space-y-6"{
        section class="rounded-2xl border border-teal-100 bg-teal-50 p-5"{
            h2 class="mb-2 text-sm font-bold text-teal-800"{"看得见的算法"}
            a href="/labs/drone.html" class="group block rounded-lg focus-visible:outline-teal-700"{
                span class="flex items-center justify-between text-lg font-bold text-slate-900 group-hover:text-teal-800"{"无人机送货"(icon("arrow-right","h-4 w-4 text-teal-700"))}
                span class="mt-1 block text-sm leading-6 text-slate-700"{"交换两次送货顺序，能把 12 公里缩短到 9 公里吗？点开地图试一试。"}
            }
            a class="mt-3 inline-block text-sm text-teal-800 underline underline-offset-4" href="https://afdian.com/a/VibeAlgoLab" target="_blank" rel="noopener noreferrer"{"我的爱发电主页"}
        }
        @if !tags.is_empty(){
            section class=(SECTION){
                div class="px-6 py-4 border-b border-gray-50"{h2 class="flex items-center gap-2 text-sm font-black text-gray-900"{(icon("layers","w-4 h-4 text-purple-500"))"分类导航"}}
                ul class="py-2"{@for t in tags.iter().take(8){
                    li{a href=(tag_link(t)) class="w-full flex items-center justify-between px-6 py-2.5 text-sm text-gray-600 hover:bg-gray-50 hover:text-blue-600 transition-colors group"{
                        span class="flex items-center gap-2 min-w-0"{span class="w-1.5 h-1.5 rounded-full bg-gray-300 group-hover:bg-blue-500 transition-colors flex-shrink-0"{} span class="truncate"{(field(t,"tag"))}}
                        span class="text-xs text-gray-400 font-mono flex-shrink-0"{(t["count"])}
                    }}
                }}
            }
            section class=(SECTION){
                div class="px-6 py-4 border-b border-gray-50"{h2 class="flex items-center gap-2 text-sm font-black text-gray-900"{(icon("hash","w-4 h-4 text-pink-500"))"标签云"}}
                div class="p-5 flex flex-wrap gap-2"{@for (i,t) in tags.iter().take(16).enumerate(){
                    a href=(tag_link(t)) class=(format!("text-xs font-bold px-2.5 py-1 rounded-full border transition-all duration-200 hover:scale-105 {}",COLORS[i%8])){(field(t,"tag")) span class="ml-1 text-[10px] opacity-60"{(t["count"])}}
                }}
            }
        }
    }}
}
fn thumb(p: &Value, small: bool) -> Markup {
    let cover = media(field(p, "cover_image"));
    html! {div class=(if small{"w-14 h-14 rounded-xl overflow-hidden bg-gray-100 flex-shrink-0"}else{"w-24 h-24 md:w-32 md:h-32 rounded-xl overflow-hidden bg-gray-100 flex-shrink-0"}){
        @if !cover.is_empty(){img src=(cover) alt=(field(p,"title")) class="w-full h-full object-cover transition-transform duration-500 group-hover:scale-105";}
        @else{div class=(format!("w-full h-full bg-gradient-to-br from-blue-100 flex items-center justify-center {}",if small{"to-purple-100"}else{"via-purple-100 to-pink-100"})){
            (icon("file-text",if small{"w-5 h-5 text-blue-400"}else{"w-8 h-8 text-blue-400"}))
        }}
    }}
}
fn ranking(posts: &[Value], hot: bool) -> Markup {
    html! {@if !posts.is_empty(){
        section class=(SECTION){
            div class="flex items-center justify-between px-6 py-4 border-b border-gray-50"{
                h2 class="flex items-center gap-2 text-sm font-black text-gray-900"{
                    @if hot{(icon("flame","w-4 h-4 text-orange-500"))"热门文章"}
                    @else{(icon("file-text","w-4 h-4 text-blue-500"))"最新文章"}
                }
                @if hot{span class="text-xs text-gray-400"{"按累计浏览量"}}
                @else{a href="#all-posts" class="flex items-center gap-1 text-xs font-bold text-gray-400 hover:text-blue-600 transition-colors"{"更多 "(icon("chevron-right","w-3 h-3"))}}
            }
            ul class="divide-y divide-gray-50"{@for (i,p) in posts.iter().enumerate(){
                li{a href=(href(p)) data-slug=(field(p,"slug")) class=(format!("flex items-center gap-4 px-6 hover:bg-gray-50/60 transition-colors group {}",if hot{"py-3.5"}else{"py-4"})){
                    @if hot{
                        span class=(format!("text-xs font-black flex-shrink-0 w-6 text-center {}",if i<3{"text-orange-500"}else{"text-gray-300"})){(i+1)}
                        (thumb(p,true))
                    }@else{span class=(format!("text-2xl font-black flex-shrink-0 w-8 text-center {}",["text-blue-500","text-purple-400","text-gray-300"][i])){(i+1)}}
                    div class="flex-1 min-w-0"{
                        h3 class="text-sm font-bold leading-snug group-hover:text-blue-600 transition-colors line-clamp-1 text-gray-900"{(field(p,"title"))}
                        div class="flex items-center gap-3 mt-1 text-xs text-gray-400"{
                            @if hot{span{(date(p))}}@else{(time_meta(p,false))}
                            @if let Some(t)=p["tags"][0].as_str(){span class="text-[10px] font-bold uppercase tracking-wider text-blue-500 bg-blue-50 px-1.5 py-0.5 rounded"{(t)}}
                        }
                    }
                    @if !hot{(icon("arrow-right","w-4 h-4 text-gray-300 group-hover:text-blue-500 group-hover:translate-x-1 transition-all flex-shrink-0"))}
                }}
            }}
        }
    }}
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
    html! {div data-filter=(words) data-slug=(field(p,"slug")) data-featured[skip] hidden[skip]{
        a href=(href(p)) class="group block"{
            article class="flex gap-5 bg-white ms-nested-card border border-gray-100 shadow-sm hover:shadow-lg transition-all duration-300 p-4 md:p-5 ms-surface"{
                (thumb(p,false))
                div class="flex flex-col flex-1 min-w-0"{
                    div class="flex items-center gap-2 mb-2"{
                        @if let Some(t)=p["tags"][0].as_str(){span class="text-[10px] font-black tracking-widest uppercase text-blue-600 bg-blue-50 px-2 py-0.5 rounded-md"{(t)}}
                        @if recent{span class="bg-gradient-to-r from-orange-400 to-amber-400 text-white text-[9px] font-extrabold tracking-wider px-2 py-0.5 rounded-full"{"NEW"}}
                    }
                    h3 class="text-base md:text-lg font-black mb-1.5 leading-snug group-hover:text-blue-600 transition-colors line-clamp-2 text-gray-900"{(field(p,"title"))}
                    p class="text-sm text-gray-500 leading-relaxed line-clamp-2 mb-2 flex-1"{(field(p,"excerpt"))}
                    div class="flex items-center gap-3 text-xs text-gray-400 mt-auto"{(time_meta(p,false))(author(p,true))}
                }
            }
        }
    }}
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
    let body = html! {div id="blog" data-mixed[mixed] data-tag[tag.is_some()] class="max-w-6xl mx-auto px-6 py-24 animate-in"{
        (heading("技术随笔",true))
        div class="relative mb-6 mt-2"{
            (icon("search","absolute left-4 top-1/2 -translate-y-1/2 w-4 h-4 text-gray-400 pointer-events-none"))
            input id="filter" type="text" aria-label="筛选当前页" placeholder="筛选当前页标题、摘要或标签…" class="w-full pl-11 pr-10 py-3 bg-white border border-gray-200 rounded-2xl text-sm text-gray-700 placeholder:text-gray-400 focus:outline-none focus:border-blue-400 transition-colors shadow-sm";
            button data-action="clear" aria-label="清空" hidden class="ms-hit-target absolute right-3 top-1/2 -translate-y-1/2 text-gray-400 hover:text-gray-700 transition-colors"{(icon("x","w-4 h-4"))}
        }
        div class="flex items-center justify-between gap-3 mb-6 text-xs text-gray-500"{
            span{"上方输入框仅筛选当前页"} a id="global" href="/search" class="text-blue-600 hover:underline whitespace-nowrap"{"全站搜索 →"}
        }
        div id="filters" hidden[mixed] class="flex items-center justify-between gap-4 mb-8 flex-wrap"{
            div class="flex items-center gap-1.5 flex-wrap ms-edge-fade px-2"{
                (icon("tag","w-3.5 h-3.5 text-gray-300 mr-1"))
                @if tag.is_some(){a href="/blog" class="text-[10px] font-bold px-2.5 py-1 rounded-full bg-gray-100 text-gray-500 hover:bg-gray-200"{"全部"}}
                @for t in tags.iter().take(10){
                    @let selected=t["tag"].as_str()==tag;
                    a href=(if selected{"/blog".into()}else{tag_link(t)}) class=(format!("text-[10px] font-black px-2.5 py-1 rounded-full uppercase tracking-widest transition-all duration-200 {}",if selected{"bg-blue-600 text-white shadow-sm"}else{"bg-gray-50 text-gray-400 border border-gray-100 hover:border-blue-300 hover:text-blue-600"})){(field(t,"tag"))}
                }
            }
            div class="flex items-center gap-1 ml-auto"{(icon("arrow-up-down","w-3.5 h-3.5 text-gray-300"))button data-action="sort" class="text-xs text-gray-400 hover:text-blue-600 transition-colors font-medium"{"最新优先"}}
        }
        p id="count" hidden[tag.is_none()] class="text-xs text-gray-400 font-mono mb-6"{@if posts.is_empty(){"没有匹配的文章"}@else{"找到 "(posts.len())" 篇文章"}}
        div id="empty" hidden[!posts.is_empty()||tag.is_none()] class="flex flex-col items-center py-20 gap-3 text-gray-400"{
            (icon("search","w-10 h-10 opacity-30")) p class="text-sm"{"没有找到匹配的文章"} a href="/blog" class="text-xs text-blue-500 hover:underline mt-1"{"清空筛选"}
        }
        @if posts.is_empty() && tag.is_none(){p class="text-gray-400 text-lg mt-4"{"还没有文章，快去后台写一篇吧。"}}
        @if mixed && !posts.is_empty(){div id="mixed"{
            div class="grid grid-cols-1 lg:grid-cols-[1fr_320px] gap-8 mb-12"{
                div class="space-y-6 min-w-0"{(ranking(&posts[..posts.len().min(3)],false))(ranking(&popular,true))}
                (side(&tags))
            }
            @if posts.len()>3{div id="all-posts" class="mb-6 scroll-mt-28"{h2 class="flex items-center gap-2 text-sm font-black text-gray-900 mb-4"{
                (icon("file-text","w-4 h-4 text-gray-400"))"全部文章" span class="text-xs text-gray-400 font-normal ml-1"{"共 "(total)" 篇"}
            }}}
        }}
        div id="items" class="space-y-4"{@for (i,p) in posts.iter().enumerate(){(item(p,mixed&&i<3))}}
        div id="pagination"{(pagination)}
    }};
    page("/blog", "技术随笔 — MindStack.", body)
}
