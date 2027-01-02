use super::*;
mod ranking;

fn digits(n: u64) -> String {
    let v = n.to_string();
    let mut out = String::new();
    for (i, c) in v.chars().enumerate() {
        if i > 0 && (v.len() - i).is_multiple_of(3) {
            out.push(',')
        }
        out.push(c);
    }
    out
}

pub async fn skill(State(pool): State<PgPool>, Param(slug): Param<String>) -> Result<Html<String>> {
    let s: Value = sqlx::query_scalar("SELECT to_jsonb(s) FROM skills s WHERE slug=$1")
        .bind(&slug)
        .fetch_optional(&pool)
        .await?
        .ok_or_else(missing)?;
    let category = field(&s, "category");
    let (color, label) = match category {
        "coding" => ("blue", "编程开发"),
        "research" => ("violet", "学术研究"),
        "creative" => ("pink", "创意设计"),
        "automation" => ("amber", "自动化"),
        "productivity" => ("emerald", "效率工具"),
        _ => ("gray", "AI 工具"),
    };
    let tone = if color == "gray" { 500 } else { 600 };
    let badge = format!(
        "text-[10px] font-black tracking-widest uppercase bg-{color}-50 text-{color}-{tone} border-{color}-200 border px-2.5 py-1 rounded-lg"
    );
    let name = field(&s, "name");
    let summary = field(&s, "chinese_summary");
    let intro = if summary.is_empty() {
        s["description"].as_str().unwrap_or("暂无简介")
    } else {
        summary
    };
    let body = field(&s, "content");
    let github = s["source_type"] == "github";
    let url = media(field(&s, "source_url"));
    let tags = rows(&s["tags"]);
    let features: Vec<_> = body
        .lines()
        .map(str::trim)
        .filter(|s| s.chars().count() > 10)
        .filter_map(|s| s.strip_prefix("- ").or_else(|| s.strip_prefix("* ")))
        .map(|s| s.replace(['*', '_', '`'], ""))
        .filter(|s| (6..150).contains(&s.chars().count()))
        .take(6)
        .collect();
    let detail = include!("skill_view.rs");
    layout::detail(
        &format!("/skills/{}", segment(&slug)),
        &format!("{name} — MindStack."),
        detail,
        &s,
    )
}

fn tabs(group: &str, current: &str) -> Result<Markup> {
    view(
        "ui.discovery",
        json!({"group":group,"active":current}),
        |key| {
            let name = match key {
                "skills" => "wrench",
                "trending" => "chart-column",
                "daily" => "flame",
                "weekly" => "calendar",
                "growth" => "trending-up",
                _ => "microscope",
            };
            icon(
                name,
                if group == "main" {
                    "w-4 h-4"
                } else {
                    "w-3.5 h-3.5"
                },
            )
        },
    )
}
pub async fn skills(State(pool): State<PgPool>, RawQuery(raw): RawQuery) -> Result<Html<String>> {
    let query = routes::params(raw);
    let show_skills = query["view"] == "skills";
    let period = match field(&query, "trending_tab") {
        "weekly" => "weekly",
        "growth" => "growth",
        _ => "daily",
    };
    let main = tabs("main", if show_skills { "skills" } else { "trending" })?;
    let body = if show_skills {
        let number = field(&query, "page").parse::<u32>().unwrap_or(1).max(1);
        let params = json!({"page":number,"pageSize":12});
        let (data, categories) = tokio::try_join!(
            data::skills(&pool, &params),
            data::list(&pool, "getSkillCategories")
        )?;
        list(data, categories, number)?
    } else {
        let items = data::rankings(&pool, period, 30).await?;
        html! {div class="mb-8"{(tabs("period",period)?)}(ranking::render(&items,period)?)}
    };
    page(
        "/skills",
        "Skills & Trending — MindStack.",
        html! {
            div id="discover" class="max-w-6xl mx-auto px-4 md:px-6 py-16 md:py-24 animate-in"{
                div class="ms-ascii-banner"{
                    div class="min-w-0"{
                        p class="font-mono text-[10px] uppercase tracking-[0.35em] text-sky-400 mb-2"{"ASCII / WASM RENDER"}
                        h2 class="text-xl md:text-2xl font-black tracking-tight text-white mb-2"{"AI Skills & Trending"}
                        p class="text-xs md:text-sm text-slate-400 leading-relaxed"{"Rust + WebAssembly 实时字符画渲染，点击右侧画面切换圆环与波浪。"}
                    }
                    canvas data-ascii-canvas="" class="ms-ascii-canvas" role="img" aria-label="ASCII 字符动画"{"ASCII"}
                }
                (main)(body)
            }
        },
    )
}

fn list(data: Value, categories: Value, number: u32) -> Result<Markup> {
    let total = data["total"].as_u64().unwrap_or_default().div_ceil(12);
    let pages = view(
        "ui.pagination",
        json!({"page":number,"total":total}),
        |key| {
            icon(
                if key == "prev" {
                    "chevron-left"
                } else {
                    "chevron-right"
                },
                "w-4 h-4",
            )
        },
    )?;
    let skills = &data["skills"];
    let indices = run(
        "skills.select",
        &json!({"rows":skills,"source":"all","sort":"stars"}),
    )?;
    Ok(html! {
        div id="skill-list" data-rows=(skills.to_string()) class="max-w-6xl mx-auto px-6 py-24 animate-in"{
            (heading("AI Skills",true))
            div class="relative mb-6 mt-2"{
                (icon("search","absolute left-4 top-1/2 -translate-y-1/2 w-4 h-4 text-gray-400 pointer-events-none"))
                input id="skill-query" type="text" placeholder="搜索技能名称、描述或标签…" class="w-full pl-11 pr-10 py-3 bg-white border border-gray-200 rounded-2xl text-sm text-gray-700 placeholder:text-gray-400 focus:outline-none focus:border-blue-400 transition-colors shadow-sm";
                button hidden data-action="skill-clear" aria-label="清空搜索" class="ms-hit-target absolute right-3 top-1/2 -translate-y-1/2 text-gray-400 hover:text-gray-700 transition-colors"{(icon("x","w-4 h-4"))}
            }
            div class="flex items-center gap-1.5 flex-wrap mb-4"{
                (icon("tag","w-3.5 h-3.5 text-gray-300 mr-1"))
                button hidden data-action="all-categories" class="text-[10px] font-bold px-2.5 py-1 rounded-full bg-gray-100 text-gray-500 hover:bg-gray-200 transition-colors"{"全部分类"}
                @for cat in rows(&categories){
                    button data-action="category" data-value=(field(cat,"category")) class="text-[10px] font-black px-2.5 py-1 rounded-full uppercase tracking-widest transition-all duration-200 bg-gray-50 text-gray-400 border border-gray-100 hover:border-blue-300 hover:text-blue-600"{(field(cat,"category"))" ("(cat["count"])")"}
                }
            }
            div class="flex items-center justify-between gap-4 mb-8 flex-wrap"{
                div class="flex items-center gap-1.5"{
                    (icon("filter","w-3.5 h-3.5 text-gray-300"))
                    @for (k,label) in [("all","全部来源"),("github","GitHub"),("reddit","Reddit"),("hn","Hacker News"),("ph","Product Hunt")]{
                        button data-action="source" data-value=(k) aria-pressed=(k=="all") class="text-[10px] font-bold px-2.5 py-1 rounded-full transition-all duration-200"{(label)}
                    }
                }
                div class="flex items-center gap-1"{
                    (icon("arrow-up-down","w-3.5 h-3.5 text-gray-300"))
                    @for (k,label) in [("updated_at","最近更新"),("stars","最多 Stars"),("created_at","最新收录")]{
                        button data-action="skill-sort" data-value=(k) aria-pressed=(k=="stars") class="text-xs font-medium px-2 py-1 rounded-lg transition-colors"{(label)}
                    }
                }
            }
            p hidden id="skill-count" class="text-xs text-gray-400 font-mono mb-6 -mt-4"{}
            @if rows(skills).is_empty(){
                div id="skill-none" class="flex flex-col items-center py-20 gap-3 text-gray-400"{(icon("star","w-10 h-10 opacity-30"))p class="text-sm"{"还没有技能数据，等待每日爬取…"}}
            }
            div hidden id="skill-empty" class="flex flex-col items-center py-20 gap-3 text-gray-400"{
                (icon("search","w-10 h-10 opacity-30"))p class="text-sm"{"没有找到匹配的技能"}
                button data-action="skill-reset" class="text-xs text-blue-500 hover:underline mt-1"{"清空筛选"}
            }
            div id="skill-grid" class="grid grid-cols-1 md:grid-cols-2 gap-6"{
                @for index in rows(&indices){
                    @let i=index.as_u64().unwrap_or_default() as usize;
                    div id=(format!("skill-{i}")){(skill_card(&skills[i]))}
                }
            }
            @if total>1{div id="skill-pages"{(pages)}}
        }
    })
}
