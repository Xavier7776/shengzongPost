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

#[cfg(test)]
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
fn unsplash_4k(id: &str) -> (String, String) {
    let base = format!("https://images.unsplash.com/photo-{id}?auto=format&fit=crop&q=90");
    let src = format!("{base}&w=3840");
    let srcset = [1280, 1920, 2560, 3840]
        .map(|w| format!("{base}&w={w} {w}w"))
        .join(", ");
    (src, srcset)
}

pub async fn home(State(pool): State<PgPool>) -> Result<Html<String>> {
    let (tags, counts, latest) = tokio::join!(
        data::tags(&pool),
        sqlx::query_scalar::<_, Value>(
            "SELECT jsonb_build_array(\
             (SELECT COUNT(*) FROM posts WHERE published),\
             (SELECT COUNT(*) FROM projects WHERE enabled),\
             (SELECT COUNT(*) FROM gallery_images))",
        )
        .fetch_one(&pool),
        data::posts(&pool, None, Some(5), 0, false)
    );
    let counts = counts.unwrap_or_else(|_| json!([0, 0, 0]));
    let latest_posts = latest.unwrap_or_default();
    let post_count = counts[0].as_u64().unwrap_or_default();
    let work_count = counts[1].as_u64().unwrap_or_default();
    let shot_count = counts[2].as_u64().unwrap_or_default();
    let (hero_src, hero_set) = unsplash_4k("1451187580459-43490279c0fa");
    let (b1_src, b1_set) = unsplash_4k("1558494949-ef010cbdcc31");
    let (b2_src, b2_set) = unsplash_4k("1736843638363-aeb3924788e2");
    let (b3_src, b3_set) = unsplash_4k("1558627563-3e383cddc94a");
    let showcase = [
        (
            "1757898023680-df17835d6b18",
            "AGENTIC RAG",
            "Mnemo · 知识引擎",
            "3.8 万行 Python 构建的 PRAOR 自适应检索闭环，融合 Qdrant、Neo4j 与 RediSearch。",
            "/work",
            "暗黑三维发光向量场波浪",
        ),
        (
            "1678366633407-7f49da199a42",
            "AI RESEARCH",
            "AI 前沿精读",
            "追踪 AttuneKV 多智能体缓存预算、四比特检索量化误差修复与 OpenSpec 规格验收。",
            "/blog",
            "暗黑金属雕塑曲面与冷冽高光",
        ),
        (
            "1762258344624-52d8c3b74c66",
            "NATIVE RUNTIME",
            "Rust Axum + Wasm",
            "单二进制服务端直出 HTML 与轻量 WebAssembly 交互内核，彻底告别臃肿前端水合开销。",
            "/work",
            "高密度哑光黑色硅片微柱阵列",
        ),
        (
            "1604869515882-4d10fa4b0492",
            "ZHIYU NOTES",
            "知屿 · 知识沉淀",
            "长程学习笔记、双层自测卡片与结构化思考工作流，把碎片灵感沉淀为可复用资产。",
            "/notes",
            "暗夜中穿透虚空的高密度光纤光束",
        ),
        (
            "1552821773-37cbce3a7965",
            "VISUAL ARCHIVE",
            "视觉摄影存档",
            "记录建筑光影、山川轮廓与城市夜色的极简影像档案馆，持续更新高清摄影作品。",
            "/gallery",
            "极简主义暗黑建筑与发光多面体",
        ),
    ];
    let outlines = [
        "MNEMO RAG",
        "AI AGENT",
        "RUST AXUM",
        "WEBASSEMBLY",
        "DEEP LEARNING",
    ];
    let mut pills: Vec<String> = [
        "PRAOR RETRIEVAL",
        "ATTUNEKV CACHE",
        "4-BIT QUANTIZATION",
        "OPENSPEC",
        "ZHIYU NOTES",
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
                div class="ms-hero-media" data-hero-media=""{
                    img src=(hero_src) srcset=(hero_set) sizes="100vw" alt="深空视角下的地球夜间神经网络光轨" fetchpriority="high" decoding="async";
                }
                canvas data-hero-earth="" class="ms-hero-earth" aria-hidden="true"{}
                div class="ms-earth-pins" data-earth-pins="" aria-hidden="true"{
                    @for (label, lat, lon) in [
                        ("北京", "39.90", "116.41"),
                        ("上海", "31.23", "121.47"),
                        ("青藏高原", "32.50", "88.00"),
                        ("东京", "35.68", "139.69"),
                        ("新加坡", "1.35", "103.82"),
                        ("伦敦", "51.51", "-0.13"),
                        ("旧金山", "37.77", "-122.42"),
                        ("纽约", "40.71", "-74.01"),
                        ("悉尼", "-33.87", "151.21"),
                    ] {
                        span class="ms-earth-pin" data-pin="" data-lat=(lat) data-lon=(lon){
                            i{} (label)
                        }
                    }
                }
                div class="ms-hero-inner"{
                    div class="ms-hero-content"{
                        button type="button" data-scramble-eyebrow="" class="ms-scramble-btn" aria-label="切换并解码技术标语"{
                            i{} span{"DEEP LEARNING · AI AGENT · RUST AXUM"}
                        }
                        h1 class="ms-hero-title"{
                            "MindStack" span class="ms-hero-dot" aria-hidden="true"{}
                        }
                        p class="ms-hero-sub"{
                            "探索 Agentic RAG、多智能体推理、深度学习量化与原生 Rust WebAssembly 系统的工程实验场。"
                        }
                        div class="ms-hero-actions"{
                            a href="/work" data-magnetic="" class="ms-hero-primary"{
                                "探索工程作品" (icon("arrow-right","w-4 h-4"))
                            }
                            a href="/blog" class="ms-hero-secondary"{"技术随笔"}
                            a href="/notes" class="ms-hero-secondary"{
                                (icon("notebook-pen","w-3.5 h-3.5")) "知屿笔记"
                            }
                            a href="/gallery" class="ms-hero-secondary"{"视觉存档"}
                        }
                        div class="ms-hero-region-bar"{
                            div class="ms-region-group" role="group" aria-label="地球观测地区"{
                                @for (key, label, active) in [
                                    ("east-asia", "东亚", true),
                                    ("europe", "欧洲", false),
                                    ("americas", "北美", false),
                                ] {
                                    button type="button" class="ms-region-btn" data-earth-region=(key) aria-pressed=(active){
                                        (label)
                                    }
                                }
                            }
                            span class="ms-hero-hint"{ i{} "拖拽旋转地球 · 4K NASA 真实地形与地区标注" }
                        }
                    }
                    div class="ms-hero-dock"{
                        div class="ms-accent-group"{
                            span{"光效色"}
                            @for (key, label, hex, active) in [
                                ("cobalt", "冰川青蓝", "#38bdf8", true),
                                ("titanium", "钛银极光", "#e2e8f0", false),
                                ("crimson", "熔岩赤红", "#ff4d2e", false),
                                ("gold", "暗夜鎏金", "#d4af6a", false),
                            ] {
                                button type="button" class="ms-accent-chip" data-home-accent=(key) data-label=(label) style=(format!("--chip:{hex}")) aria-label=(label) aria-pressed=(active) title=(label){}
                            }
                            span data-accent-name="" class="ms-accent-name"{"冰川青蓝"}
                        }
                        div class="ms-dock-stats"{
                            span{ strong{(post_count)} "随笔" }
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
                            p class="ms-home-eyebrow-dark"{"SYSTEMS & CURATION"}
                            h2 class="ms-home-heading"{"核心研究与工程矩阵"}
                        }
                        a href="/work" class="ms-home-link group"{
                            "查看全部作品" (icon("chevron-right","ml-1 size-5 transition-transform group-hover:translate-x-1"))
                        }
                    }
                    div class="ms-home-accordion" aria-label="核心主题 4K 视觉画册"{
                        @for (i, (id, tag, title, sub, target, alt)) in showcase.iter().enumerate() {
                            @let (src, srcset) = unsplash_4k(id);
                            a href=(target) class=(if i == 0 { "ms-home-slice is-active" } else { "ms-home-slice" }){
                                img src=(src) srcset=(srcset) sizes="(max-width: 767px) 80vw, 60vw" alt=(alt) loading=(if i == 0 { "eager" } else { "lazy" }) decoding="async";
                                div class="ms-home-slice-text"{
                                    div class="ms-home-slice-meta"{
                                        span class="ms-home-slice-index"{(format!("{:02}", i + 1))}
                                        span class="ms-home-slice-tag"{(tag)}
                                    }
                                    strong{(title)}
                                    p{(sub)}
                                }
                            }
                        }
                    }
                }
            }
            section id="systems" class="ms-systems-section" data-home-spot=""{
                div class="max-w-7xl mx-auto px-6"{
                    div class="mb-8 flex items-end justify-between gap-4"{
                        div{
                            p class="ms-home-eyebrow-dark"{"FLAGSHIP ARCHITECTURE"}
                            h2 class="ms-home-heading"{"核心系统架构剖析"}
                        }
                        a href="/work" class="ms-home-link group"{
                            "查看完整作品集" (icon("chevron-right","ml-1 size-5 transition-transform group-hover:translate-x-1"))
                        }
                    }
                    div class="ms-systems-grid"{
                        a href="/work" class="ms-spot-card ms-sys-card"{
                            div class="ms-spot-inner"{
                                div{
                                    div class="ms-sys-head"{ span class="ms-sys-idx"{"01"} span class="ms-sys-tag"{"AGENTIC RAG"} }
                                    h3 class="ms-sys-title"{"Mnemo · 知识引擎"}
                                    p class="ms-sys-sub"{"3.8 万行 Python 构建的 PRAOR 自适应检索闭环，打通多跳图谱推理、混合召回与自我反思验证。"}
                                }
                                div class="ms-sys-pipe" aria-label="Mnemo 数据流"{
                                    span class="ms-sys-node"{"QueryPlanner"} span class="ms-sys-arrow"{"→"}
                                    span class="ms-sys-node"{"Qdrant + BM25"} span class="ms-sys-arrow"{"→"}
                                    span class="ms-sys-node"{"Neo4j 图谱"} span class="ms-sys-arrow"{"→"}
                                    span class="ms-sys-node"{"RediSearch"} span class="ms-sys-arrow"{"→"}
                                    span class="ms-sys-node"{"Reflector"}
                                }
                                div class="ms-sys-metrics"{
                                    div class="ms-sys-metric"{ strong{"38K+ LOC"} span{"Python Core"} }
                                    div class="ms-sys-metric"{ strong{"4-Store"} span{"Hybrid Index"} }
                                    div class="ms-sys-metric"{ strong{"PRAOR"} span{"Agent Loop"} }
                                }
                                span class="ms-sys-cta"{ "查看架构详情" span{"↗"} }
                            }
                        }
                        a href="/work" class="ms-spot-card ms-sys-card"{
                            div class="ms-spot-inner"{
                                div{
                                    div class="ms-sys-head"{ span class="ms-sys-idx"{"02"} span class="ms-sys-tag"{"NATIVE ENGINE"} }
                                    h3 class="ms-sys-title"{"MindStack · 原生站"}
                                    p class="ms-sys-sub"{"放弃重型 JS 前端水合，用 Rust Axum + Maud 服务端直出 HTML 与轻量 WebAssembly 交互内核。"}
                                }
                                div class="ms-sys-pipe" aria-label="MindStack 架构流"{
                                    span class="ms-sys-node"{"Axum SSR"} span class="ms-sys-arrow"{"→"}
                                    span class="ms-sys-node"{"Maud HTML"} span class="ms-sys-arrow"{"→"}
                                    span class="ms-sys-node"{"Wasm 内核"} span class="ms-sys-arrow"{"→"}
                                    span class="ms-sys-node"{"PostgreSQL SQLx"} span class="ms-sys-arrow"{"→"}
                                    span class="ms-sys-node"{"WebGL2"}
                                }
                                div class="ms-sys-metrics"{
                                    div class="ms-sys-metric"{ strong{"Single Bin"} span{"Native Deploy"} }
                                    div class="ms-sys-metric"{ strong{"0 KB React"} span{"Zero Hydration"} }
                                    div class="ms-sys-metric"{ strong{"<15ms"} span{"Edge TTFB"} }
                                }
                                span class="ms-sys-cta"{ "探索技术栈" span{"↗"} }
                            }
                        }
                        a href="/notes" class="ms-spot-card ms-sys-card"{
                            div class="ms-spot-inner"{
                                div{
                                    div class="ms-sys-head"{ span class="ms-sys-idx"{"03"} span class="ms-sys-tag"{"ZHIYU NOTES"} }
                                    h3 class="ms-sys-title"{"知屿 · 长程学习系统"}
                                    p class="ms-sys-sub"{"重构后的零卡顿知识工作空间：GPU 加速知识图谱、防抖长文编辑器、间隔复习与完整数据备份。"}
                                }
                                div class="ms-sys-pipe" aria-label="知屿系统流"{
                                    span class="ms-sys-node"{"ProseMirror AST"} span class="ms-sys-arrow"{"→"}
                                    span class="ms-sys-node"{"GPU 知识图谱"} span class="ms-sys-arrow"{"→"}
                                    span class="ms-sys-node"{"间隔复习栈"} span class="ms-sys-arrow"{"→"}
                                    span class="ms-sys-node"{"AI 溯源问答"} span class="ms-sys-arrow"{"→"}
                                    span class="ms-sys-node"{"SHA256 备份"}
                                }
                                div class="ms-sys-metrics"{
                                    div class="ms-sys-metric"{ strong{"Instant"} span{"Local Search"} }
                                    div class="ms-sys-metric"{ strong{"GPU 120Hz"} span{"Reflow-Free"} }
                                    div class="ms-sys-metric"{ strong{"SM-2"} span{"Spaced Review"} }
                                }
                                span class="ms-sys-cta"{ "打开知屿空间" span{"↗"} }
                            }
                        }
                    }
                }
            }
            @if !latest_posts.is_empty() {
                section id="deep-reads" class="ms-reads-section"{
                    div class="max-w-7xl mx-auto px-6"{
                        div class="mb-8 flex items-end justify-between gap-4"{
                            div{
                                p class="ms-home-eyebrow-dark"{"LATEST DEEP-READS"}
                                h2 class="ms-home-heading"{"精选技术精读"}
                            }
                            a href="/blog" class="ms-home-link group"{
                                "全部随笔 (" (post_count) ")" (icon("chevron-right","ml-1 size-5 transition-transform group-hover:translate-x-1"))
                            }
                        }
                        div class="ms-reads-list"{
                            @for (i, p) in latest_posts.iter().enumerate() {
                                @let first_tag = p["tags"][0].as_str().unwrap_or("技术随笔");
                                @let minutes = p["readingMinutes"].as_u64().unwrap_or(8);
                                a href=(href(p)) class="ms-read-row"{
                                    span class="ms-read-num"{(format!("{:02}", i + 1))}
                                    div class="ms-read-main"{
                                        h3{(field(p, "title"))}
                                        @if !field(p, "excerpt").is_empty() {
                                            p{(field(p, "excerpt"))}
                                        }
                                    }
                                    div class="ms-read-meta"{
                                        span class="ms-read-tag"{(first_tag)}
                                        span{(date(p)) " · " (minutes) " 分钟"}
                                    }
                                    span class="ms-read-arrow"{"↗"}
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
                            p class="ms-home-eyebrow-dark"{"WORKSPACE & SYSTEMS"}
                            h2 class="ms-home-heading"{"深入 MindStack 生态"}
                        }
                        span class="font-mono text-[11px] tracking-[0.14em] text-slate-500 hidden sm:inline"{"4K ULTRA-HD · OBSIDIAN"}
                    }
                    div class="ms-bento"{
                        div class="ms-spot-card ms-bento-photo ms-bento-span-5"{
                            div class="ms-spot-inner"{
                                img class="ms-bento-bg" src=(b1_src) srcset=(b1_set) sizes="(max-width: 1023px) 100vw, 42vw" alt="暗黑数据中心机柜与光纤矩阵" loading="lazy" decoding="async";
                                div class="ms-bento-scrim" aria-hidden="true"{}
                                div class="ms-bento-fg"{
                                    p class="font-mono text-[10px] font-bold uppercase tracking-[0.3em] mb-2.5" style="color:var(--ms-home-accent)"{"SYSTEMS & ARTICLES"}
                                    h3 class="text-2xl font-black tracking-tight text-white mb-2"{"工程架构与技术精读"}
                                    p class="text-sm text-slate-200/80 leading-relaxed max-w-md"{"Mnemo 3.8 万行 Agentic RAG 实战、大模型检索量化、KV 缓存与软件工程一致性复盘。"}
                                }
                                div class="ms-bento-fg flex items-center justify-between gap-3 text-xs font-bold"{
                                    div class="flex items-center gap-4 text-slate-200/90"{
                                        a href="/blog" class="hover:text-white border-b border-white/30 pb-0.5"{"技术随笔"}
                                        a href="/work" class="hover:text-white border-b border-white/30 pb-0.5"{"工程作品"}
                                    }
                                    a href="/blog" style="color:var(--ms-home-accent)"{"进入 →"}
                                }
                            }
                        }
                        a href="/exams" class="ms-bento-poster" data-parallax-poster=""{
                            div class="ms-poster-inner"{
                                img src=(b2_src) srcset=(b2_set) sizes="(max-width: 1023px) 100vw, 33vw" alt="冷光斜射的暗黑竖向建筑百叶" loading="lazy" decoding="async";
                                div class="ms-bento-scrim" aria-hidden="true"{}
                                div class="ms-poster-copy"{
                                    p class="font-mono text-[10px] font-bold uppercase tracking-[0.3em] text-sky-300 mb-2.5"{"3D PARALLAX // PRACTICE"}
                                    h3 class="text-2xl font-black tracking-tight text-white mb-2"{"考证练习室"}
                                    p class="text-sm text-slate-200/80 leading-relaxed"{"8 科免费试做 · AI 论文诊断 · 自定义题库生成"}
                                }
                                div class="ms-poster-copy flex items-center justify-between text-xs font-bold text-sky-200"{
                                    span{"移动指针感受景深高光"}
                                    span{"进入 →"}
                                }
                                div class="ms-poster-glare" aria-hidden="true"{}
                            }
                        }
                        div class="ms-spot-card ms-bento-photo ms-bento-span-3"{
                            div class="ms-spot-inner"{
                                img class="ms-bento-bg" src=(b3_src) srcset=(b3_set) sizes="(max-width: 1023px) 100vw, 25vw" alt="暗夜对称玻璃双塔建筑仰拍" loading="lazy" decoding="async";
                                div class="ms-bento-scrim" aria-hidden="true"{}
                                div class="ms-bento-fg"{
                                    p class="font-mono text-[10px] font-bold uppercase tracking-[0.26em] text-slate-300/80 mb-2.5"{"WORKSPACE & LABS"}
                                    h3 class="text-xl font-black tracking-tight text-white mb-2"{"知屿与实验舱"}
                                    p class="text-sm text-slate-200/75 leading-relaxed"{"知屿笔记 · 无人机仿真 · 个人档案"}
                                }
                                div class="ms-bento-fg flex items-center justify-between text-xs font-bold text-slate-200/90"{
                                    a href="/projects" class="hover:text-white"{"关于我 →"}
                                    a href="/labs/drone.html" style="color:var(--ms-home-accent)"{"无人机 →"}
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
                                    span{"AI 精读、Agent 与系统设计长文"}
                                }
                            }
                        }
                        a href="/work" class="ms-spot-card ms-portal-card"{
                            div class="ms-spot-inner"{
                                div class="ms-portal-top"{ b{"02"} span{(work_count)" 个"} }
                                div class="ms-portal-body"{
                                    div class="flex items-baseline justify-between"{
                                        strong{"工程作品"} span class="ms-portal-arrow"{"↗"}
                                    }
                                    span{"Mnemo、MindStack 与开源项目"}
                                }
                            }
                        }
                        a href="/notes" class="ms-spot-card ms-portal-card"{
                            div class="ms-spot-inner"{
                                div class="ms-portal-top"{ b{"03"} span{"ZHIYU"} }
                                div class="ms-portal-body"{
                                    div class="flex items-baseline justify-between"{
                                        strong{"知屿笔记"} span class="ms-portal-arrow"{"↗"}
                                    }
                                    span{"双层自测卡片与结构化复盘"}
                                }
                            }
                        }
                        a href="/gallery" class="ms-spot-card ms-portal-card"{
                            div class="ms-spot-inner"{
                                div class="ms-portal-top"{ b{"04"} span{(shot_count)" 张"} }
                                div class="ms-portal-body"{
                                    div class="flex items-baseline justify-between"{
                                        strong{"视觉存档"} span class="ms-portal-arrow"{"↗"}
                                    }
                                    span{"建筑光影、山川与夜色摄影档案"}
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
