//! HTML adapter for the existing Rust component tree. Slot values are rendered
//! markup. Text and attribute values are always escaped, including database data.
use crate::*;
use maud::{DOCTYPE, Markup, PreEscaped, Render, html};
use std::sync::LazyLock;

pub fn segment(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes())
        .collect::<String>()
        .replace('+', "%20")
}
pub fn media(src: &str) -> &str {
    if src.starts_with("https://")
        || src.starts_with('/') && !src.starts_with("//") && !src.contains('\\')
    {
        src
    } else {
        ""
    }
}
pub fn icon(name: &str, class: &str) -> Markup {
    static ICONS: LazyLock<Value> = LazyLock::new(|| {
        serde_json::from_str(include_str!("../assets/icons.json")).expect("valid icon data")
    });
    html! {svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class=(format!("lucide lucide-{name} {class}")) aria-hidden="true" {
        (PreEscaped(field(&ICONS,name)))
    }}
}
pub fn heading(title: &str, space: bool) -> Markup {
    html! {div class=(if space{"mb-16"}else{""}){
        h2 class="text-3xl md:text-4xl font-black tracking-tight text-gray-900"{(title)}
        div class="w-12 h-1 bg-blue-600 mt-4 rounded-full" {}
    }}
}

fn render(node: &Value, out: &mut String, slot: &dyn Fn(&str) -> Markup) {
    if let Some(s) = node.as_str() {
        s.render_to(out);
        return;
    }
    if let Some(key) = node["slot"].as_str() {
        slot(key).render_to(out);
        return;
    }
    let tag = field(node, "tag");
    let name = match tag {
        "link" | "route" => "a",
        "a" | "article" | "b" | "button" | "div" | "em" | "h1" | "h2" | "h3" | "header" | "i"
        | "img" | "li" | "main" | "nav" | "ol" | "p" | "section" | "small" | "span" | "strong"
        | "time" | "ul" => tag,
        _ => return,
    };
    out.push('<');
    out.push_str(name);
    for (key, val) in node["props"].as_object().into_iter().flatten() {
        if val.is_null() {
            continue;
        }
        let attr = match key.as_str() {
            "key" => continue,
            "action" => "data-action",
            "dateTime" => "datetime",
            "tabIndex" => "tabindex",
            "target" | "rel" | "type" => key,
            "className" => "class",
            "fetchPriority" => "fetchpriority",
            "srcSet" => "srcset",
            "disabled" | "hidden" if val == &false => continue,
            "style" => "style",
            "id" | "href" | "title" | "role" | "alt" | "loading" | "disabled" | "hidden"
            | "src" | "sizes" | "decoding" => key,
            k if k.starts_with("aria-") || k.starts_with("data-") => k,
            _ => continue,
        };
        let content = match attr {
            "style" => val
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(key, v)| {
                    let css = match key.as_str() {
                        "backgroundColor" => "background-color",
                        "animationDelay" => "animation-delay",
                        "animationDuration" => "animation-duration",
                        "background" | "width" | "left" | "--flight" | "--lift" | "--spin" => key,
                        _ => return None,
                    };
                    let value = v.as_str()?;
                    value
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"#%.-".contains(&b))
                        .then(|| format!("{css}:{value}"))
                })
                .collect::<Vec<_>>()
                .join(";"),
            "class" if tag == "link" => format!("relative {}", val.as_str().unwrap_or_default()),
            "href"
                if !val.as_str().is_some_and(|s| {
                    (s.starts_with('/') && !s.starts_with("//") && !s.contains('\\'))
                        || s.starts_with("https://")
                        || s.starts_with("mailto:")
                }) =>
            {
                continue;
            }
            "src" => media(val.as_str().unwrap_or_default()).to_owned(),
            _ => val
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| val.to_string()),
        };
        out.push(' ');
        out.push_str(attr);
        out.push_str("=\"");
        content.render_to(out);
        out.push('"');
    }
    out.push('>');
    if name == "img" {
        return;
    }
    for child in rows(&node["children"]) {
        render(child, out, slot)
    }
    out.push_str("</");
    out.push_str(name);
    out.push('>');
}
pub fn view(op: &str, data: Value, slot: impl Fn(&str) -> Markup) -> Result<Markup> {
    let nodes = run(op, &data)?;
    let mut out = String::new();
    for child in rows(&nodes) {
        render(child, &mut out, &slot)
    }
    Ok(PreEscaped(out))
}
pub fn empty() -> Markup {
    html! {}
}

fn navigation(path: &str) -> Result<Markup> {
    let links = view(
        "ui.nav",
        json!({"path":path,"dark":path=="/gallery"}),
        |_| empty(),
    )?;
    let mobile = view("ui.nav", json!({"path":path,"mobile":true}), |_| {
        icon("chevron-right", "w-4 h-4 text-gray-600")
    })?;
    let reader = path.starts_with("/blog/");
    let brand = |small: bool| {
        html! {
            a href="/" class=(if small{"relative flex items-center gap-2"}else{"relative flex items-center gap-2.5"}){
                img src="/logo.png" alt="MindStack" width=(if small{24}else{32}) height=(if small{24}else{32}) class=(if small{"w-6 h-6 rounded-full"}else{"w-8 h-8 rounded-full logo-swing"});
                span class=(if small{"tracking-tighter text-lg font-black text-gray-900"}else{"tracking-tighter text-2xl font-black transition-colors text-gray-900"}){"Mind" span class="text-blue-600"{"Stack"}}
                @if reader&&!small{span class="reader-site-label"{"技术手册"}}
            }
        }
    };
    Ok(html! {
        nav id="bar" data-gallery[path=="/gallery"] class=(if reader{"reader-site-nav fixed top-0 left-0 right-0 z-50"}else{"fixed top-0 left-0 right-0 z-50 transition-all duration-500 translate-y-0 bg-transparent py-6"}) aria-label="主导航"{
            div id="progress" aria-hidden="true" class="absolute bottom-0 left-0 right-0 h-[2px] origin-left bg-gradient-to-r from-blue-600 to-sky-400" style="transform:scaleX(0);opacity:0"{}
            div class=(if reader{"reader-site-nav-inner flex items-center justify-between"}else{"max-w-6xl mx-auto px-6 flex items-center justify-between"}){
                (brand(false))
                div class=(format!("hidden items-center md:flex space-x-5 lg:space-x-8 xl:space-x-10 {}",if reader{"reader-desktop-links"}else{""})){
                    (links)
                    a href="/search" class="relative nav-option flex items-center gap-2 text-xs font-black tracking-widest py-2 text-gray-600 hover:text-gray-900" title="搜索 (Cmd/Ctrl + K)"{
                        (icon("search","w-4 h-4")) span class="hidden lg:inline"{"搜索"}
                        kbd class="hidden lg:inline-block text-[10px] font-mono rounded px-1.5 py-0.5 border border-gray-200 bg-gray-100 text-gray-600"{"⌘K"}
                    }
                    a href="/login" class="relative text-xs font-black tracking-widest transition-colors duration-300 px-4 py-2 rounded-xl border border-gray-200 text-gray-600 hover:bg-blue-50 hover:text-blue-700 hover:border-blue-200"{"登录"}
                }
                div class=(if reader{"flex md:hidden items-center gap-2 reader-mobile-links"}else{"flex md:hidden items-center gap-2"}){
                    a href="/login" class="relative text-xs font-black transition-colors px-3 py-1.5 rounded-xl border border-gray-200 text-gray-500 hover:text-gray-900"{"登录"}
                    button data-action="menu" aria-controls="drawer" aria-label="打开菜单" aria-expanded="false" class="w-9 h-9 flex items-center justify-center rounded-xl transition-colors hover:bg-gray-100"{(icon("menu","w-5 h-5 text-gray-700"))}
                }
            }
        }
        dialog id="drawer" class="site-drawer" aria-label="站点导航" closedby="any"{
            div class="flex items-center justify-between px-6 py-5 border-b border-gray-50"{
                (brand(true))
                button data-action="close" autofocus aria-label="关闭导航" class="w-8 h-8 flex items-center justify-center rounded-xl hover:bg-gray-100 transition-colors"{(icon("x","w-4 h-4 text-gray-500"))}
            }
            div class="min-h-0 flex-1 overflow-y-auto overscroll-contain py-4 px-3"{
                p class="text-[10px] font-black uppercase tracking-widest text-gray-600 px-3 mb-2"{"导航"}
                (mobile)
                a href="/search" class="relative flex items-center justify-between px-3 py-3 rounded-xl text-sm font-bold text-gray-700 hover:bg-blue-50 hover:text-blue-700 active:bg-blue-100 transition-colors"{
                    span class="flex items-center gap-2"{(icon("search","w-4 h-4 text-gray-600"))"搜索"}
                    kbd class="text-[10px] font-mono text-gray-600 bg-gray-100 border border-gray-200 rounded px-1.5 py-0.5"{"⌘K"}
                }
            }
            div class="px-3 py-4 border-t border-gray-50"{
                a href="/login" class="relative w-full flex items-center justify-center py-2.5 rounded-xl text-sm font-black text-white bg-blue-600 hover:bg-blue-700 transition-colors"{"登录 / 注册"}
            }
        }
    })
}
pub fn page(path: &str, title: &str, content: Markup) -> Result<axum::response::Html<String>> {
    let nav = navigation(path)?;
    let body = view("ui.shell", json!(path), |slot| match slot {
        "nav" => nav.clone(),
        "page" => content.clone(),
        "top" => {
            html! {button hidden id="top" data-action="top" aria-label="回到顶部" class="fixed bottom-8 right-8 z-50 w-11 h-11 rounded-full bg-blue-600 text-white shadow-lg hover:bg-blue-700 hover:shadow-xl transition-all duration-300 flex items-center justify-center animate-in"{(icon("arrow-up","w-5 h-5"))}}
        }
        "footer" => footer(),
        _ => empty(),
    })?;
    Ok(axum::response::Html(html!{
        (DOCTYPE)
        html lang="zh"{
            head{
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                @if path.starts_with("/admin")||path=="/notes"||path.starts_with("/study/questions"){meta name="robots" content="noindex,nofollow";}
                meta name="theme-color" content="#2563eb";
                title{(title)}
                link rel="icon" href="/favicon.ico";
                link rel="alternate" type="application/rss+xml" href="/feed.xml";
                link rel="stylesheet" href=(asset_path("site.css"));
                link rel="stylesheet" href=(asset_path("fonts.css"));
                @if path=="/study"{meta name="robots" content="noindex,nofollow";link rel="stylesheet" href=(asset_path("desk.css"));}
                @if path.starts_with("/skills/"){link rel="stylesheet" href=(asset_path("skill.css"));}
                @if path.starts_with("/work/"){link rel="stylesheet" href=(asset_path("work.css"));}
                link rel="preload" href=(asset_path(if path=="/skills/research"{"research_bg.wasm"}else{"site_bg.wasm"})) type="application/wasm" as="fetch" crossorigin;
                script type="module" src=(asset_path(if path=="/skills/research"{"research.js"}else{"site.js"})){}
            }
            body class="overflow-x-hidden"{(body)}
        }
    }.into_string()))
}

fn footer() -> Markup {
    // Original 3.83228:1 design surface. A small local displacement map
    // follows the pointer without a separate 3D runtime or a perpetual loop.
    html! {
        footer class="relative w-full bg-[#FAFAF8] overflow-hidden animate-footer-fade" style="height:calc((min(100vw,1600px) + 40px)/3.83228);padding:20px"{
            svg id="signature" class="block w-full h-full max-w-[1600px] mx-auto" viewBox="0 0 2299 600" preserveAspectRatio="none" xmlns="http://www.w3.org/2000/svg" role="img" aria-label="MindStack · Xavier"{
                defs{
                    radialGradient id="ripple" gradientUnits="userSpaceOnUse" cx="1149" cy="300" r="350"{
                        stop offset="0" stop-color="#ff1000"{}
                        stop offset=".45" stop-color="#b95300"{}
                        stop offset="1" stop-color="#808000"{}
                    }
                    rect id="warp-map" width="2299" height="600" fill="url(#ripple)"{}
                    filter id="warp" color-interpolation-filters="sRGB"{
                        feImage href="#warp-map" x="0" y="0" width="2299" height="600" result="map"{}
                        feDisplacementMap id="warp-scale" in="SourceGraphic" in2="map" xChannelSelector="R" yChannelSelector="G" scale="0"{}
                    }
                }
                g id="signature-art" font-family="Inter,-apple-system,sans-serif"{
                    @for y in (0..600).step_by(40){path stroke="#000" stroke-opacity=".035" d=(format!("M0 {y}H2299")){}}
                    text x="87" y="72" fill="#000" opacity=".45" font-size="23"{"MINDSTACK"}
                    text x="87" y="156" opacity=".25" font-size="25"{"Xavier"}
                    text x="87" y="355" font-size="250" font-weight="800" fill="#1a1a1a" textLength="1333" lengthAdjust="spacingAndGlyphs"{"Mind" tspan fill="#2563eb"{"Stack"}}
                    text x="87" y="409" font-weight="300" font-size="35" opacity=".35"{"Deep learning · Time series · AI Research"}
                    circle cx="95" cy="521" r="7.2" fill="#2563eb"{}
                    text x="111" y="528" font-size="23" opacity=".3"{"Zshengzong"}
                    rect x="1513" y="60" width="770" height="492" rx="6" fill="white" fill-opacity=".7" stroke="black" stroke-opacity=".08"{}
                    rect x="1513" y="60" width="770" height="54" fill="black" opacity=".025"{}
                    @for (i,col) in ["#ff5f56","#ffbd2e","#27c93f"].iter().enumerate(){circle cx=(1536+i*28) cy="87" r="8.4" fill=(col) opacity=".7"{}}
                    g font-family="Courier New,monospace" font-size="24.6" fill="#0006"{
                        text x="1898" y="97" text-anchor="middle" font-size="23" fill="#0005"{"mindstack — site status"}
                        text x="1532" y="156" fill="#059669"{"$ " tspan fill="#000b"{"mindstack --status"}}
                        @for (y,key,value) in [(211,"Stack","Rust · Axum · Wasm"),(266,"Sections","Blog · Trending · Projects"),(308,"Features","Search · Reading history")]{
                            text x="1532" y=(y){tspan fill="#0891b2"{"[INFO] "} (key)": " tspan fill="#000b"{(value)}}
                        }
                        @for (y,label) in [(363,"distortion footer deployed"),(405,"local fonts loaded"),(447,"more coming soon...")]{
                            text x="1561" y=(y){tspan fill=(if y==447{"#7c3aed"}else{"#059669"}){(if y==447{"→ "}else{"✓ "})}(label)}
                        }
                        rect x="1532" y="490" width="14" height="21" fill="#059669"{}
                    }
                }
            }
        }
    }
}
