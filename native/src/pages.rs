use crate::{layout::*, *};
use axum::{
    extract::{Path as Param, RawQuery, State},
    response::Html,
};
use maud::{Markup, PreEscaped, html};

mod article;
pub(crate) mod asset;
mod gallery;
pub use gallery::gallery;
mod skills;
pub use skills::{skill, skills};
mod blog;
mod content;
mod search;
mod work;
pub use article::article;
pub use blog::blog;
pub use search::search;
pub use work::{print, project, work};

fn date(p: &Value) -> &str {
    field(p, "created_at").get(..10).unwrap_or_default()
}
fn href(p: &Value) -> String {
    format!("/blog/{}", segment(field(p, "slug")))
}
fn author(p: &Value) -> Markup {
    let name = field(p, "author_name");
    let image = media(field(p, "author_avatar"));
    html! {@if !name.is_empty(){
        span class="flex items-center gap-1.5 ml-auto truncate min-w-0"{
            span class="flex-shrink-0 w-5 h-5 rounded-full overflow-hidden bg-blue-100 flex items-center justify-center"{
                @if !image.is_empty(){img src=(image) alt=(name) width="20" height="20" class="w-full h-full object-cover";}
                @else{span class="text-blue-600 text-[9px] font-black"{(name.chars().take(1).collect::<String>().to_uppercase())}}
            }
            span class="truncate"{(name)}
        }
    }}
}
fn time_meta(p: &Value, reading: bool) -> Markup {
    html! {
        span class="flex items-center gap-1"{(icon("calendar","w-3 h-3"))(date(p))}
        span class="flex items-center gap-1"{(icon("clock","w-3 h-3"))(p["readingMinutes"])" 分钟" @if reading{"阅读"}}
    }
}
fn card_tags(p: &Value) -> Markup {
    html! {@if !rows(&p["tags"]).is_empty(){
        div class="flex flex-wrap gap-1.5 mb-4"{
            @for t in rows(&p["tags"]).iter().take(4){
                span class="text-[10px] uppercase tracking-widest font-bold bg-gray-50 text-gray-400 px-2 py-0.5 rounded-md border border-gray-100"{(t.as_str().unwrap_or_default())}
            }
        }
    }}
}
fn blog_card(p: &Value, i: usize) -> Markup {
    let gradients = [
        "from-blue-900 via-blue-700 to-indigo-800",
        "from-violet-900 via-purple-700 to-fuchsia-800",
        "from-slate-800 via-blue-900 to-cyan-900",
        "from-indigo-900 via-blue-800 to-sky-700",
    ];
    let cover = media(field(p, "cover_image"));
    html! {
        div class="transition-all duration-700" style=(format!("transition-delay:{}ms",i*80)){
            div class="h-full" data-card{
                a href=(href(p)) class="group block h-full"{
                    article class="flex flex-col h-full bg-white rounded-2xl overflow-hidden border border-gray-100/80 shadow-sm"{
                        div class="px-5 pt-5"{h3 class="line-clamp-2 text-base font-black leading-snug text-gray-900 transition-colors group-hover:text-blue-600"{(field(p,"title"))}}
                        div class=(format!("relative mt-3 aspect-[16/9] shrink-0 overflow-hidden bg-gray-50 md:order-first md:mt-0 {}",if cover.is_empty(){"hidden md:block"}else{""})){
                            @if !cover.is_empty(){img src=(cover) loading="lazy" alt=(field(p,"title")) class="w-full h-full object-cover transition-transform duration-500 group-hover:scale-105";}
                            @else{div class=(format!("w-full h-full bg-gradient-to-br {}",gradients[i%4])){}}
                            @if let Some(tag)=p["tags"][0].as_str(){div class="absolute top-3 left-3 flex items-center gap-2"{span class="text-[10px] font-black tracking-widest uppercase bg-white/20 backdrop-blur-sm text-white px-2.5 py-1 rounded-lg border border-white/20"{(tag)}}}
                        }
                        div class="flex flex-col flex-1 p-5"{
                            p class="text-sm text-gray-500 leading-relaxed mb-4 line-clamp-3"{(field(p,"excerpt"))}
                            (card_tags(p))
                            div class="flex items-center gap-3 text-xs text-gray-400 pt-3 border-t border-gray-50 mt-auto"{(time_meta(p,true))(author(p)) span class="text-gray-300 group-hover:text-blue-400 transition-colors text-base leading-none"{"↗"}}
                        }
                    }
                }
            }
        }
    }
}
fn skill_card(s: &Value) -> Markup {
    let category = match field(s, "category") {
        "coding" => "编程开发",
        "research" => "学术研究",
        "creative" => "创意设计",
        "automation" => "自动化",
        "productivity" => "效率工具",
        _ => "AI 工具",
    };
    html! {div data-card{
        a href=(format!("/skills/{}",segment(field(s,"slug")))) class="group block h-full"{
            article class="flex flex-col h-full bg-white rounded-2xl overflow-hidden border border-gray-100/80 shadow-sm p-6 min-h-[320px]"{
                div class="flex items-center justify-between mb-4"{
                    span class="text-[10px] font-black tracking-widest uppercase bg-blue-50 text-blue-600 px-2.5 py-1 rounded-lg"{(category)}
                    span class="flex items-center gap-1 text-xs text-amber-500 font-bold"{(icon("star","w-3.5 h-3.5 fill-amber-400 text-amber-400"))(s["stars"].as_u64().unwrap_or_default())}
                }
                h3 class="text-lg font-black text-gray-900 mb-3 leading-snug group-hover:text-blue-600 transition-colors"{(field(s,"name"))}
                p class="text-sm text-gray-600 leading-relaxed mb-4 flex-1 line-clamp-5"{(s["chinese_summary"].as_str().or(s["description"].as_str()).unwrap_or("暂无简介"))}
                (card_tags(s))
                div class="flex items-center gap-3 text-xs text-gray-400 pt-3 border-t border-gray-50 mt-auto"{
                    span class="flex items-center gap-1"{(icon("globe","w-3 h-3"))(field(s,"source_type"))}
                    span class="flex items-center gap-1 ml-auto"{(icon("clock","w-3 h-3"))(field(s,"updated_at").get(..10).unwrap_or_default())}
                    span class="text-gray-300 group-hover:text-blue-400 transition-colors text-base leading-none"{"↗"}
                }
            }
        }
    }}
}

fn section(title: &str, kind: &str, cards: Vec<Markup>) -> Result<Markup> {
    view(
        "ui.section",
        json!({"title":title,"kind":kind,"empty":cards.is_empty()}),
        |slot| match slot {
            "heading" => heading(title, false),
            "arrow" => icon(
                "chevron-right",
                "ml-1 size-5 transition-transform group-hover:translate-x-1",
            ),
            "cards" => html! {@for card in &cards{(card)}},
            _ => empty(),
        },
    )
}

pub async fn home(State(pool): State<PgPool>) -> Result<Html<String>> {
    let options = json!({"pageSize":4,"sort":"stars"});
    let (posts, skills, slides) = tokio::join!(
        data::posts(&pool, None, Some(4), 0, false),
        data::skills(&pool, &options),
        data::list(&pool, "getEnabledHeroSlides")
    );
    let blogs = section(
        "最近洞察",
        "blog",
        posts?
            .iter()
            .enumerate()
            .map(|(i, p)| blog_card(p, i))
            .collect(),
    )?;
    let skills = section(
        "SKILL",
        "skills",
        rows(&skills?["skills"]).iter().map(skill_card).collect(),
    )?;
    let mut slides: Vec<Value> = rows(&slides.unwrap_or_default())
        .iter()
        .filter_map(|s| {
            let src = media(field(s, "img"));
            (!src.is_empty())
                .then(|| json!({"src":src,"title":s["title"],"subtitle":s["subtitle"]}))
        })
        .collect();
    if slides.is_empty() {
        slides = serde_json::from_str(include_str!("../assets/slides.json")).expect("slides")
    }
    let hero = view("ui.hero", json!({"slides":slides}), |slot| match slot {
        "arrow" => icon(
            "arrow-right",
            "w-4 h-4 group-hover:translate-x-1 transition-transform",
        ),
        "pen" => icon("notebook-pen", "size-4"),
        "left" => icon("chevron-left", "w-5 h-5 text-gray-700"),
        _ => icon("chevron-right", "w-5 h-5 text-gray-700"),
    })?;
    let page_body = view("ui.home", Value::Null, |slot| match slot {
        "hero" => {
            html! {div id="slides" data-items=(serde_json::to_string(&slides).unwrap()){(hero)}}
        }
        "blog" => blogs.clone(),
        "skills" => skills.clone(),
        _ => icon("chevron-right", "shrink-0"),
    })?;
    page("/", "MindStack", page_body)
}
