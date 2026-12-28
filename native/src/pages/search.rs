use super::*;
fn highlight(text: &str, term: &str) -> Markup {
    if term.is_empty() {
        return html! {(text)};
    }
    let mut rest = text;
    let mut result = String::new();
    let needle = term.to_ascii_lowercase();
    while let Some(i) = rest.to_ascii_lowercase().find(&needle) {
        let (a, b) = rest.split_at(i);
        result.push_str(
            &html! {(a)mark class="bg-yellow-200 text-gray-900 rounded px-0.5"{(&b[..term.len()])}}
                .into_string(),
        );
        rest = &b[term.len()..];
    }
    result.push_str(&html! {(rest)}.into_string());
    PreEscaped(result)
}
pub async fn search(State(pool): State<PgPool>, RawQuery(raw): RawQuery) -> Result<Html<String>> {
    let q = data::search(&pool, &routes::params(raw)).await?;
    let term = field(&q, "q");
    let searched = !term.is_empty();
    let tools = view(
        "ui.search",
        json!({"searched":searched,"kind":q["type"],"total":q["total"],"counts":q["counts"]}),
        |slot| match slot {
            "search" => icon("search", "w-12 h-12 opacity-30"),
            "sort" => {
                html! {select id="order" aria-label="搜索排序" class="border border-gray-200 rounded-lg p-2 bg-white text-gray-700"{
                    option value="relevance" selected[q["sort"]=="relevance"]{"相关性优先"}
                    option value="newest" selected[q["sort"]=="newest"]{"最新优先"}
                }}
            }
            _ => empty(),
        },
    )?;
    let data = rows(&q["results"]);
    let cards: Vec<_> = data
        .iter()
        .map(|row| {
            let mut card = row.clone();
            card["image"] = (!media(field(row, "image")).is_empty()).into();
            card["excerpt"] = (!field(row, "excerpt").is_empty()).into();
            card
        })
        .collect();
    let results = view(
        "ui.results",
        json!({"rows":cards,"page":q["page"],"totalPages":q["totalPages"]}),
        |slot| match slot {
            "post" => icon("file-text", "w-3 h-3"),
            "skill" => icon("code-xml", "w-3 h-3"),
            "gallery" => icon("image", "w-3 h-3"),
            _ => {
                let i = slot
                    .find(|c: char| c.is_ascii_digit())
                    .unwrap_or(slot.len());
                let (key, n) = slot.split_at(i);
                let Some(r) = n.parse::<usize>().ok().and_then(|n| data.get(n)) else {
                    return empty();
                };
                if key == "image" {
                    html! {img src=(media(field(r,"image"))) alt=(field(r,"title")) width="64" height="64" class="w-full h-full object-cover";}
                } else {
                    highlight(field(r, key), term)
                }
            }
        },
    )?;
    let recent = if searched && q["counts"]["all"] == 0 {
        data::posts(&pool, None, Some(4), 0, false).await?
    } else {
        vec![]
    };
    page(
        "/search",
        "搜索 — MindStack.",
        html! {
            div id="search" class="max-w-6xl mx-auto px-6 py-24"{
                div class="mb-8"{
                    h1 class="text-3xl font-black text-gray-900 tracking-tight mb-2"{"搜索"}
                    p class="text-sm text-gray-500"{"在博客、Skills、画廊中搜索内容"}
                }
                form id="query" action="/search" class="relative mb-6"{
                    (icon("search","absolute left-4 top-1/2 -translate-y-1/2 w-5 h-5 text-gray-400 z-10"))
                    input type="text" name="q" id="q" aria-label="全站搜索关键词" autofocus autocomplete="off" placeholder="输入关键词…" maxlength="120" value=(term) class="w-full pl-12 pr-12 py-4 text-base bg-white border border-gray-200 rounded-2xl focus:outline-none focus:border-blue-500 focus:ring-2 focus:ring-blue-500/20 transition-all";
                    button type="button" aria-label="清空搜索" data-action="clear" hidden[!searched] class="absolute right-4 top-1/2 -translate-y-1/2 w-6 h-6 flex items-center justify-center rounded-full hover:bg-gray-100 transition-colors z-10"{(icon("x","w-4 h-4 text-gray-400"))}
                    div hidden id="history" class="absolute top-full left-0 right-0 mt-2 bg-white border border-gray-200 rounded-xl shadow-lg overflow-hidden z-20"{
                        div class="flex items-center justify-between px-4 py-2 border-b border-gray-100"{
                            span class="flex items-center gap-1.5 text-xs font-bold text-gray-500"{(icon("clock","w-3.5 h-3.5"))"搜索历史"}
                            button type="button" data-action="forget" class="text-xs text-gray-400 hover:text-red-500 transition-colors"{"清空"}
                        }
                        ul id="recent" class="max-h-80 overflow-y-auto"{}
                    }
                }
                div id="matches"{
                    (tools)
                    @if searched && data.is_empty(){
                        div class="flex flex-col items-center py-10 gap-3 text-gray-400"{
                            (icon("search","w-12 h-12 opacity-30"))
                            p class="text-sm"{"没有找到与「"(term)"」相关的内容"}
                            p class="text-xs text-gray-400"{@if q["total"]==0{"试试其他关键词或分类"}@else{"当前页没有结果，请返回前一页"}}
                            @if !recent.is_empty(){div class="w-full mt-6"{
                                div class="flex items-center gap-2 mb-4 justify-center"{(icon("trending-up","w-4 h-4 text-gray-400"))span class="text-sm font-bold text-gray-600"{"未找到相关结果,试试这些最新内容"}}
                                div class="grid grid-cols-1 md:grid-cols-2 gap-3"{@for p in &recent{a href=(href(p)) class="group flex items-start gap-3 bg-white border border-gray-100 rounded-xl p-3 hover:border-gray-200 transition-colors"{(field(p,"title"))}}}
                            }}
                        }
                    }
                    (results)
                }
            }
        },
    )
}
