use crate::{layout::*, *};
use axum::{
    extract::{Path as Param, RawQuery, State},
    response::Html,
};
use maud::{Markup, PreEscaped, html};

mod article;
pub(crate) mod asset;
mod gallery;
mod related;
pub use gallery::gallery;
mod skills;
pub use skills::{skill, skills};
mod blog;
pub(crate) mod content;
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
fn author(p: &Value, compact: bool) -> Markup {
    let name = field(p, "author_name");
    let image = media(field(p, "author_avatar"));
    html! {@if !name.is_empty(){
        span class="flex items-center gap-1.5 ml-auto truncate min-w-0"{
            span class="flex-shrink-0 w-5 h-5 rounded-full overflow-hidden bg-blue-100 flex items-center justify-center"{
                @if !image.is_empty(){img src=(image) alt=(name) width="20" height="20" class="w-full h-full object-cover";}
                @else{span class="text-blue-600 text-[9px] font-black"{(name.chars().take(1).collect::<String>().to_uppercase())}}
            }
            span class=(if compact{"truncate hidden sm:inline"}else{"truncate"}){(name)}
        }
    }}
}
fn time_meta(p: &Value, reading: bool) -> Markup {
    html! {
        span class="flex items-center gap-1"{(icon("calendar","w-3 h-3"))(date(p))}
        span class="flex items-center gap-1"{(icon("clock","w-3 h-3"))(p["readingMinutes"])" 分钟" @if reading{"阅读"}}
    }
}
fn card_tags(p: &Value, skill: bool) -> Markup {
    html! {@if !rows(&p["tags"]).is_empty(){
        div class="flex flex-wrap gap-1.5 mb-4"{
            @for t in rows(&p["tags"]).iter().take(if skill{4}else{usize::MAX}){
                span class=(format!("text-[10px] uppercase tracking-widest font-bold bg-gray-50 {} px-2 py-0.5 rounded-md border border-gray-100",if skill{"text-gray-500"}else{"text-gray-400"})){(t.as_str().unwrap_or_default())}
            } @if skill && rows(&p["tags"]).len()>4{span class="text-[10px] text-gray-400 px-1"{"+"(rows(&p["tags"]).len()-4)}}
        }
    }}
}
// Optional local variants use <original filename>-<width>.avif. Keep the
// original URL for remote covers and browsers without AVIF support.
pub(crate) fn cover_set(src: &str) -> Option<&'static str> {
    COVERS.get()?.get(src).map(String::as_str)
}
static COVERS: std::sync::OnceLock<std::collections::HashMap<String, String>> =
    std::sync::OnceLock::new();
pub(crate) fn index_covers(dir: &Path) {
    COVERS.get_or_init(|| {
        let mut sizes = std::collections::HashMap::<String, Vec<u32>>::new();
        for file in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = file.file_name();
            let Some((src, width)) = name
                .to_str()
                .and_then(|s| s.strip_suffix(".avif"))
                .and_then(|s| s.rsplit_once('-'))
            else {
                continue;
            };
            if src.contains('.')
                && let Ok(w @ 1..) = width.parse::<u32>()
            {
                sizes.entry(format!("/{src}")).or_default().push(w);
            }
        }
        sizes
            .into_iter()
            .map(|(path, mut widths)| {
                widths.sort_unstable();
                let srcset = widths
                    .iter()
                    .map(|w| format!("/responsive{path}-{w}.avif {w}w"))
                    .collect::<Vec<_>>()
                    .join(", ");
                (path, srcset)
            })
            .collect()
    });
}
fn blog_card(p: &Value, i: usize) -> Markup {
    let gradients = [
        "from-blue-900 via-blue-700 to-indigo-800",
        "from-violet-900 via-purple-700 to-fuchsia-800",
        "from-slate-800 via-blue-900 to-cyan-900",
        "from-indigo-900 via-blue-800 to-sky-700",
    ];
    let cover = media(field(p, "cover_image"));
    let cover = if let Some((base, params)) = cover.split_once('?') {
        let rest = params
            .split('&')
            .filter(|s| {
                *s != "fit=crop"
                    && !s
                        .strip_prefix("h=")
                        .is_some_and(|n| n.parse::<u32>().is_ok())
            })
            .collect::<Vec<_>>()
            .join("&");
        if rest.is_empty() {
            base.to_string()
        } else {
            format!("{base}?{rest}")
        }
    } else {
        cover.to_string()
    };
    html! {
        div data-reveal class="transition-all duration-700 opacity-100 translate-y-0" style=(format!("transition-delay:{}ms",i*80)){
            div class="transition-all duration-300 ease-out h-full" data-card{
                a href=(href(p)) class="group block h-full"{
                    article class="flex flex-col h-full bg-white rounded-2xl overflow-hidden border border-gray-100/80 shadow-sm"{
                        div class="px-5 pt-5"{h3 class="line-clamp-2 text-base font-black leading-snug text-gray-900 transition-colors group-hover:text-blue-600"{(field(p,"title"))}}
                        div class=(format!("relative mt-3 aspect-[16/9] shrink-0 overflow-hidden bg-gray-50 md:order-first md:mt-0 {}",if cover.is_empty(){"hidden md:block"}else{""})){
                            @if !cover.is_empty(){
                                picture {
                                    @if let Some(set)=COVERS.get().and_then(|m|m.get(&cover)) {
                                        source type="image/avif" sizes="(max-width: 767px) calc(100vw - 48px), (max-width: 1200px) calc((100vw - 72px) / 2), 540px" srcset=(set);
                                    }
                                    img src=(cover) loading="lazy" decoding="async" style="position:absolute;inset:0;color:transparent" alt=(field(p,"title")) class="w-full h-full object-cover transition-transform duration-500 group-hover:scale-105";
                                }
                            }
                            @else{div class=(format!("w-full h-full bg-gradient-to-br {}",gradients[i%4])){}}
                            @if let Some(tag)=p["tags"][0].as_str(){div class="absolute top-3 left-3 flex items-center gap-2"{span class="text-[10px] font-black tracking-widest uppercase bg-white/20 backdrop-blur-sm text-white px-2.5 py-1 rounded-lg border border-white/20"{(tag)}}}
                        }
                        div class="flex flex-col flex-1 px-5 pb-5 pt-2"{
                            p class="text-sm text-gray-500 leading-relaxed line-clamp-2 mb-4 flex-1"{(field(p,"excerpt"))}
                            (card_tags(p,false))
                            div class="flex items-center gap-3 text-xs text-gray-400 pt-3 border-t border-gray-50 mt-auto"{(time_meta(p,true))(author(p,false)) span class=(format!("{} text-gray-300 group-hover:text-blue-400 transition-colors text-base leading-none",if field(p,"author_name").is_empty(){"ml-auto"}else{"flex-shrink-0"})){"↗"}}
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
    let color = match field(s, "category") {
        "coding" => "bg-blue-50 text-blue-600",
        "research" => "bg-violet-50 text-violet-600",
        "creative" => "bg-pink-50 text-pink-600",
        "automation" => "bg-amber-50 text-amber-600",
        "productivity" => "bg-emerald-50 text-emerald-600",
        _ => "bg-gray-50 text-gray-500",
    };
    let fresh = chrono::DateTime::parse_from_rfc3339(field(s, "created_at"))
        .is_ok_and(|d| chrono::Utc::now().signed_duration_since(d) <= chrono::Duration::days(3));
    let digits = s["stars"].as_u64().unwrap_or_default().to_string();
    let stars = digits
        .chars()
        .enumerate()
        .fold(String::new(), |mut out, (i, c)| {
            if i != 0 && (digits.len() - i) % 3 == 0 {
                out.push(',')
            }
            out.push(c);
            out
        });
    html! {div data-card class="transition-all duration-300 ease-out h-full"{
        a href=(format!("/skills/{}",segment(field(s,"slug")))) class="group block h-full"{
            article class="flex flex-col h-full bg-white rounded-2xl overflow-hidden border border-gray-100/80 shadow-sm p-6 min-h-[320px]"{
                div class="flex items-center justify-between mb-4"{
                    div class="flex items-center gap-2"{span class=(format!("text-[10px] font-black tracking-widest uppercase {color} px-2.5 py-1 rounded-lg")){(category)}
                    @if fresh{span class="bg-gradient-to-r from-orange-400 to-amber-400 text-white text-[9px] font-extrabold tracking-wider px-2 py-0.5 rounded-full shadow-md shadow-orange-200/50 animate-bounce"{"NEW"}}}
                    span class="flex items-center gap-1 text-xs text-amber-500 font-bold"{(icon("star","w-3.5 h-3.5 fill-amber-400 text-amber-400"))(stars)}
                }
                h3 class="text-lg font-black text-gray-900 mb-3 leading-snug group-hover:text-blue-600 transition-colors"{(field(s,"name"))}
                p class="text-sm text-gray-600 leading-relaxed mb-4 flex-1 line-clamp-5"{(s["chinese_summary"].as_str().or(s["description"].as_str()).unwrap_or("暂无简介"))}
                (card_tags(s,true))
                div class="flex items-center gap-3 text-xs text-gray-400 pt-3 border-t border-gray-50 mt-auto"{
                    span class="flex items-center gap-1"{(icon(if s["source_type"]=="github"{"github"}else{"globe"},"w-3 h-3"))(field(s,"source_type"))}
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
            "heading" => {
                html! {div data-reveal class="transition-all duration-1000 opacity-100 translate-y-0"{
                    h2 class="text-3xl md:text-4xl font-black tracking-tight text-gray-900"{(title)}
                    div class="w-12 h-1 bg-blue-600 mt-4 rounded-full" {}
                }}
            }
            "arrow" => icon(
                "chevron-right",
                "ml-1 size-5 transition-transform group-hover:translate-x-1",
            ),
            "cards" => html! {@for card in &cards{(card)}},
            _ => empty(),
        },
    )
}

fn responsive_slide(item: &mut Value) {
    let src = field(item, "src");
    let unsplash = src.starts_with("https://images.unsplash.com/");
    if !unsplash
        && !regex_lite::Regex::new(r"^https://res\.cloudinary\.com/[\w-]+/image/upload/v\d+/")
            .unwrap()
            .is_match(src)
    {
        return;
    }
    let variant = |w: u32| -> String {
        if unsplash && let Ok(mut url) = url::Url::parse(src) {
            let pairs = url
                .query_pairs()
                .into_owned()
                .filter(|(k, _)| k != "w" && k != "auto")
                .collect::<Vec<_>>();
            url.query_pairs_mut()
                .clear()
                .extend_pairs(pairs)
                .append_pair("w", &w.to_string())
                .append_pair("auto", "format");
            url.into()
        } else {
            src.replacen(
                "/image/upload/",
                &format!("/image/upload/c_limit,w_{w},f_auto,q_auto/"),
                1,
            )
        }
    };
    let srcset = [480, 768, 1152, 1600, 2208]
        .map(|w| format!("{} {w}w", variant(w)))
        .join(", ");
    let fallback = variant(1152);
    item["src"] = json!(fallback);
    item["srcSet"] = json!(srcset);
    item["sizes"] = json!("(max-width: 1152px) calc(100vw - 48px), 1104px");
}
#[test]
fn responsive_cards_keep_fallback_and_spacing() {
    index_covers(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/responsive"));
    let local = blog_card(
        &json!({"cover_image":"/study-window.webp?fit=crop&h=320"}),
        1,
    )
    .into_string();
    assert!(
        local.contains(
            "study-window.webp-640.avif 640w, /responsive/study-window.webp-750.avif 750w"
        )
    );
    assert!(local.contains(r#"img src="/study-window.webp""#));
    assert!(local.contains("px-5 pb-5 pt-2"));
    assert!(local.contains("transition-delay:80ms"));
    let remote = blog_card(
        &json!({"cover_image":"https://example.invalid/cover.webp"}),
        0,
    )
    .into_string();
    assert!(!remote.contains("srcset="));
    assert!(remote.contains(r#"img src="https://example.invalid/cover.webp""#));
    let empty = blog_card(&json!({}), 0).into_string();
    assert!(empty.contains("hidden md:block"));
    assert!(!empty.contains("<picture"));
}
#[test]
fn home_sources() {
    let mut img = json!({"src":"https://images.unsplash.com/img?w=2000&q=80"});
    responsive_slide(&mut img);
    assert_eq!(field(&img, "srcSet").matches("w=").count(), 5);
    assert!(field(&img, "src").contains("q=80&w=1152"));
    let mut img = json!({"src":"https://res.cloudinary.com/demo/image/upload/v123/name.jpg"});
    responsive_slide(&mut img);
    assert!(field(&img, "src").contains("w_1152,f_auto,q_auto/v123/"));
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
        rows(&skills?["skills"]).iter().enumerate().map(|(i,s)|html!{div data-reveal class="transition-all duration-700 opacity-100 translate-y-0" style=(format!("transition-delay:{}ms",i*80)){(skill_card(s))}}).collect(),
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
    slides.iter_mut().for_each(responsive_slide);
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
