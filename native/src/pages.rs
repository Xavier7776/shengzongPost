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
#[cfg(test)]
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
                    article class="flex flex-col h-full bg-white rounded-2xl overflow-hidden border border-gray-100/80 shadow-sm ms-surface"{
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
            article class="flex flex-col h-full bg-white rounded-2xl overflow-hidden border border-gray-100/80 shadow-sm p-6 min-h-[320px] ms-surface"{
                div class="flex items-center justify-between mb-4"{
                    div class="flex items-center gap-2"{span class=(format!("text-[10px] font-black tracking-widest uppercase {color} px-2.5 py-1 rounded-lg")){(category)}
                    @if fresh{span class="bg-gradient-to-r from-orange-400 to-amber-400 text-white text-[9px] font-extrabold tracking-wider px-2 py-0.5 rounded-full shadow-sm"{"NEW"}}}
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
    let (slides, tags, counts) = tokio::join!(
        data::list(&pool, "getEnabledHeroSlides"),
        data::tags(&pool),
        sqlx::query_scalar::<_, Value>(
            "SELECT jsonb_build_array(\
             (SELECT COUNT(*) FROM posts WHERE published),\
             (SELECT COUNT(*) FROM skills),\
             (SELECT COUNT(*) FROM projects WHERE enabled),\
             (SELECT COUNT(*) FROM gallery_images))",
        )
        .fetch_one(&pool)
    );
    let counts = counts.unwrap_or_else(|_| json!([0, 0, 0, 0]));
    let post_count = counts[0].as_u64().unwrap_or_default();
    let skill_count = counts[1].as_u64().unwrap_or_default();
    let work_count = counts[2].as_u64().unwrap_or_default();
    let shot_count = counts[3].as_u64().unwrap_or_default();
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
    let outlines = [
        "RUST AXUM",
        "WEBASSEMBLY",
        "AI AGENT",
        "OBSIDIAN LAB",
        "BAYER 4×4",
    ];
    let mut pills: Vec<String> = [
        "MULTI-AGENT",
        "LONG-TERM MEMORY",
        "3D PARALLAX",
        "CSS ACCORDION",
        "ZERO JS FRAMEWORK",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    for t in tags.unwrap_or_default().iter().take(4) {
        let name = field(t, "tag").trim();
        if !name.is_empty() && !pills.iter().any(|x| x.eq_ignore_ascii_case(name)) {
            pills.push(name.to_uppercase());
        }
    }
    let page_body = html! {
        div {
            section class="ms-hero" aria-label="MindStack 首页主视觉"{
                canvas data-ripple-bg="" class="ms-hero-ripple" aria-hidden="true"{}
                div class="ms-hero-inner"{
                    div class="ms-hero-copy"{
                        button type="button" data-scramble-eyebrow="" class="ms-scramble-btn" aria-label="切换并解码技术标语"{
                            i{} span{"RUST AXUM + WEBASSEMBLY"}
                        }
                        h1 class="ms-hero-title"{
                            "MindStack" span class="ms-hero-dot" aria-hidden="true"{}
                        }
                        p class="ms-hero-sub"{
                            "全黑曜石个人实验场：聚焦 AI Agent 架构、原生 Rust WebAssembly 与克制而震撼的数字视觉体验。"
                        }
                        div class="ms-hero-actions"{
                            a href="/work" data-magnetic="" class="ms-hero-primary"{
                                "查看作品" (icon("arrow-right","w-4 h-4"))
                            }
                            a href="/blog" class="ms-hero-secondary"{"技术随笔"}
                            a href="/notes" class="ms-hero-secondary"{
                                (icon("notebook-pen","w-3.5 h-3.5")) "知屿笔记"
                            }
                            a href="/skills" class="ms-hero-secondary"{"Skills"}
                            a href="/gallery" class="ms-hero-secondary"{"视觉存档"}
                        }
                        p class="ms-hero-hint"{"CLICK BACKGROUND FOR RIPPLE · DRAG SCULPTURE TO ORBIT"}
                    }
                    figure class="ms-hero-stage"{
                        canvas data-hero-sculpt="" class="ms-hero-sculpt" role="img" aria-label="可拖动的三维线框雕塑"{}
                        figcaption class="ms-hero-caption"{
                            span data-sculpt-label=""{ b{"FIG. 01"} "  TREFOIL KNOT" }
                            button type="button" data-sculpt-prev="" class="ms-sculpt-btn" aria-label="上一个形态"{"←"}
                            button type="button" data-sculpt-next="" class="ms-sculpt-btn" aria-label="下一个形态"{"→"}
                        }
                    }
                    div class="ms-hero-dock"{
                        div class="ms-accent-group"{
                            span{"主题色"}
                            @for (key, label, hex, active) in [
                                ("lime", "电光酸橙", "#b6ff3b", true),
                                ("cobalt", "极客冰蓝", "#38bdf8", false),
                                ("crimson", "编辑朱红", "#ff4d2e", false),
                                ("gold", "奢牌鎏金", "#c9a25e", false),
                            ] {
                                button type="button" class="ms-accent-chip" data-home-accent=(key) data-label=(label) style=(format!("--chip:{hex}")) aria-label=(label) aria-pressed=(active) title=(label){}
                            }
                            span data-accent-name="" class="ms-accent-name"{"电光酸橙"}
                        }
                        div class="ms-dock-stats"{
                            span{ strong{(post_count)} "随笔" }
                            span{ strong{(skill_count)} "Skills" }
                            span{ strong{(work_count)} "作品" }
                            span{ strong{(shot_count)} "存档" }
                        }
                    }
                }
            }
            div class="ms-home-ribbon" aria-label="技术关键词"{
                div class="ms-marquee ms-edge-fade"{
                    div class="ms-marquee-track"{
                        @for hidden in [false, true] {
                            div class="ms-marquee-group" aria-hidden=[hidden.then_some("true")]{
                                @for (i, term) in outlines.iter().enumerate() {
                                    span class="ms-ribbon-outline"{(term)}
                                    @if let Some(pill) = pills.get(i) {
                                        span class="ms-ribbon-pill"{ i{} (pill) }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            section id="showcase" class="ms-home-showcase"{
                div class="max-w-7xl mx-auto px-6"{
                    div class="mb-8 flex items-end justify-between gap-4"{
                        div{
                            p class="ms-home-eyebrow-dark"{"VISUAL CURATION · ACT 03"}
                            h2 class="ms-home-heading"{"摄影与灵感画册"}
                        }
                        a href="/gallery" class="ms-home-link group"{
                            "进入画廊" (icon("chevron-right","ml-1 size-5 transition-transform group-hover:translate-x-1"))
                        }
                    }
                    div class="ms-home-accordion" aria-label="精选视觉手风琴"{
                        @for (i, slide) in slides.iter().take(5).enumerate() {
                            @let src = field(slide, "src");
                            @let title = field(slide, "title");
                            @let sub = field(slide, "subtitle");
                            a href="/gallery" class=(if i == 0 { "ms-home-slice is-active" } else { "ms-home-slice" }){
                                img src=(src) srcset=[slide["srcSet"].as_str()] sizes=[slide["sizes"].as_str()] alt=(title) loading=(if i == 0 { "eager" } else { "lazy" }) decoding="async";
                                div class="ms-home-slice-text"{
                                    span class="ms-home-slice-index"{(format!("{:02}", i + 1))}
                                    strong{(title)}
                                    @if !sub.is_empty(){ p{(sub)} }
                                }
                            }
                        }
                    }
                }
            }
            section id="lab-bento" class="ms-bento-section" data-home-spot=""{
                div class="max-w-7xl mx-auto px-6"{
                    div class="mb-8 flex items-end justify-between gap-4"{
                        div{
                            p class="ms-home-eyebrow-dark"{"INTERACTIVE LAB · ACT 04"}
                            h2 class="ms-home-heading"{"实时实验与快速入口"}
                        }
                        span class="font-mono text-[11px] tracking-[0.14em] text-slate-500 hidden sm:inline"{"SPOTLIGHT BORDER ACTIVE"}
                    }
                    div class="ms-bento"{
                        div class="ms-spot-card ms-bento-ascii"{
                            div class="ms-spot-inner"{
                                div class="flex items-start justify-between gap-3"{
                                    div{
                                        p class="font-mono text-[10px] font-bold uppercase tracking-[0.3em] mb-1.5" style="color:var(--ms-home-accent)"{"ASCII ENGINE"}
                                        h3 class="text-xl font-black tracking-tight text-white"{"AI Skills & Trending"}
                                        p class="text-xs text-slate-400 mt-1"{"点击下方字符画切换 3D 圆环与正弦波浪"}
                                    }
                                    a href="/skills" class="shrink-0 text-xs font-bold hover:opacity-80" style="color:var(--ms-home-accent)"{"进入 →"}
                                }
                                canvas data-ascii-canvas="" class="ms-ascii-canvas" role="img" aria-label="实时 ASCII 字符动画"{"ASCII"}
                                div class="flex items-center gap-3 text-xs font-semibold text-slate-400"{
                                    a href="/skills" class="hover:text-white"{"每日榜单"}
                                    span class="opacity-30"{"/"}
                                    a href="/skills?view=skills" class="hover:text-white"{"技能库"}
                                    span class="opacity-30"{"/"}
                                    a href="/skills/research" class="hover:text-white"{"Research 工作台"}
                                }
                            }
                        }
                        a href="/exams" class="ms-bento-poster" data-parallax-poster=""{
                            div class="ms-poster-inner"{
                                div class="ms-poster-ring" aria-hidden="true"{}
                                div class="ms-poster-ring ms-poster-ring-sm" aria-hidden="true"{}
                                div class="ms-poster-copy"{
                                    p class="font-mono text-[10px] font-bold uppercase tracking-[0.3em] text-emerald-300 mb-3"{"3D PARALLAX MONOLITH"}
                                    h3 class="text-2xl font-black tracking-tight text-white mb-2"{"考证练习室"}
                                    p class="text-sm text-emerald-100/80 leading-relaxed"{"8 科免费试做 · AI 论文诊断 · 自定义题库生成"}
                                }
                                div class="ms-poster-copy flex items-center justify-between text-xs font-bold text-emerald-200"{
                                    span{"移动指针感受多层景深"}
                                    span{"进入 →"}
                                }
                                div class="ms-poster-glare" aria-hidden="true"{}
                            }
                        }
                        div class="ms-spot-card ms-bento-dither"{
                            div class="ms-spot-inner"{
                                div{
                                    p class="font-mono text-[10px] font-bold uppercase tracking-[0.26em] text-slate-400 mb-1"{"BAYER 4×4"}
                                    h3 class="text-lg font-black tracking-tight text-white"{"暗色印刷点阵"}
                                }
                                canvas data-dither-canvas="" class="ms-dither-canvas" role="img" aria-label="暗色点阵交互画布"{"BAYER"}
                                div class="flex items-center justify-between text-xs font-bold text-slate-400"{
                                    a href="/projects" class="hover:text-white"{"关于我 →"}
                                    a href="/labs/drone.html" class="hover:opacity-80" style="color:var(--ms-home-accent)"{"无人机实验 →"}
                                }
                            }
                        }
                    }
                    div class="ms-portal-grid" aria-label="站点模块入口"{
                        a href="/blog" class="ms-spot-card ms-portal-card"{
                            div class="ms-spot-inner"{
                                div class="ms-portal-top"{ b{"01"} span{(post_count)" 篇"} }
                                div class="ms-portal-body"{
                                    div class="flex items-baseline justify-between"{
                                        strong{"技术随笔"} span class="ms-portal-arrow"{"↗"}
                                    }
                                    span{"Rust、Agent 与系统设计长文"}
                                }
                            }
                        }
                        a href="/skills" class="ms-spot-card ms-portal-card"{
                            div class="ms-spot-inner"{
                                div class="ms-portal-top"{ b{"02"} span{(skill_count)" 项"} }
                                div class="ms-portal-body"{
                                    div class="flex items-baseline justify-between"{
                                        strong{"AI Skills"} span class="ms-portal-arrow"{"↗"}
                                    }
                                    span{"每日榜单、工具流与 Research"}
                                }
                            }
                        }
                        a href="/work" class="ms-spot-card ms-portal-card"{
                            div class="ms-spot-inner"{
                                div class="ms-portal-top"{ b{"03"} span{(work_count)" 个"} }
                                div class="ms-portal-body"{
                                    div class="flex items-baseline justify-between"{
                                        strong{"工程作品"} span class="ms-portal-arrow"{"↗"}
                                    }
                                    span{"已上线全栈与交互项目"}
                                }
                            }
                        }
                        a href="/projects" class="ms-spot-card ms-portal-card"{
                            div class="ms-spot-inner"{
                                div class="ms-portal-top"{ b{"04"} span{"LABS"} }
                                div class="ms-portal-body"{
                                    div class="flex items-baseline justify-between"{
                                        strong{"关于与实验"} span class="ms-portal-arrow"{"↗"}
                                    }
                                    span{"知屿 · 无人机 · 个人档案"}
                                }
                            }
                        }
                    }
                }
            }
        }
    };
    page("/", "MindStack", page_body)
}
