use super::*;
fn source(image: &Value) -> &str {
    media(field(image, "url"))
}
pub async fn gallery(State(pool): State<PgPool>, RawQuery(raw): RawQuery) -> Result<Html<String>> {
    let selected = field(&routes::params(raw), "image").parse::<i64>().ok();
    let items=sqlx::query_scalar::<_,Value>("SELECT to_jsonb(g) FROM (SELECT id,url,COALESCE(NULLIF(title,''),'无标题') AS title,COALESCE(NULLIF(category,''),'Photo') AS category,description,tags,width,height,likes FROM gallery_images ORDER BY is_featured DESC,sort_order ASC,created_at DESC) g").fetch_all(&pool).await?;
    let images: Vec<_> = items
        .into_iter()
        .filter(|i| !source(i).is_empty())
        .map(|mut item| {
            if let Some(set) = COVERS.get().and_then(|m| m.get(source(&item))) {
                item["srcset"] = json!(set);
            }
            item
        })
        .collect();
    let active = images.iter().position(|img| img["id"].as_i64() == selected);
    let state = run("gallery.select", &json!({"rows":images,"category":"ALL"}))?;
    let controls = view(
        "ui.gallery",
        json!({"categories":state["categories"],"category":"ALL","view":"masonry"}),
        |key| {
            icon(
                if key == "film" { "film" } else { "layout-grid" },
                "h-4 w-4",
            )
        },
    )?;
    let tags:Vec<(String,i32)>=sqlx::query_as("SELECT t, COUNT(*)::int AS count FROM gallery_images,unnest(tags) AS t GROUP BY t ORDER BY count DESC LIMIT 30").fetch_all(&pool).await?;
    let first = images
        .get(active.unwrap_or_default())
        .unwrap_or(&Value::Null);
    page(
        "/gallery",
        "视觉存档 — MindStack.",
        html! {
            div id="gallery" class="bg-[#0a0b0d]" data-rows=(json!(images).to_string()) data-initial=[active]{
                section class="relative min-h-[100svh] ms-dvh overflow-hidden text-white"{
                    img id="gallery-image" sizes="100vw" srcset=[first["srcset"].as_str()] src=[(!images.is_empty()).then(||source(first))] alt="" fetchpriority="high" class="absolute inset-0 w-full h-full gallery-hero-image object-cover object-[72%_center] sm:object-[58%_center]";
                    button data-action="expand" class="absolute inset-0 z-[1] cursor-zoom-in" aria-label=(format!("查看 {}",field(first,"title"))){}
                    div class="pointer-events-none absolute inset-0 z-[2] bg-black/5"{}
                    div class="pointer-events-none absolute inset-0 z-[2] bg-gradient-to-b from-black/40 via-black/0 to-black/55"{}
                    div class="pointer-events-none absolute inset-0 z-[2] bg-gradient-to-r from-black/30 via-transparent to-black/10"{}
                    div class="pointer-events-none absolute inset-0 z-10"{
                        header class="absolute left-6 top-24 max-w-[34rem] sm:left-10 sm:top-[17%] lg:left-[5.5vw]"{
                            h1 class="text-[clamp(2.8rem,5vw,4.25rem)] font-black leading-none tracking-[-0.06em] text-white drop-shadow-sm"{"视觉存档" span class="text-blue-500"{"."}}
                            p class="mt-4 font-mono text-[10px] uppercase tracking-[0.48em] text-white/80 sm:text-[11px]"{"Visual Archive · " span id="gallery-total"{(images.len())}" Works"}
                            div id="photo-label" class="mt-10 sm:mt-16" aria-live="polite"{
                                span class="mb-5 block h-px w-4 bg-white/80"{}
                                h2 class="max-w-sm text-xl font-semibold tracking-wide text-white sm:text-2xl"{(field(first,"title"))}
                                p class="mt-2 text-sm font-semibold text-blue-500"{(field(first,"category"))}
                                (like())
                            }
                            div hidden class="photo-empty pointer-events-auto mt-12 max-w-sm"{(empty_state())}
                        }
                        nav id="photo-index" class="pointer-events-auto absolute right-4 top-1/2 hidden -translate-y-1/2 flex-col sm:flex lg:right-7" aria-label="作品导航"{
                            @for (i,img) in images.iter().enumerate(){button data-action="pick" data-index=(i) aria-label=(field(img,"title")){(format!("{:02}",i+1))}}
                        }
                        @for (action,side,symbol) in [("previous","left","chevron-left"),("following","right","chevron-right")]{
                            button data-action=(action) class=(format!("pointer-events-auto absolute bottom-[152px] {side}-6 hidden items-center gap-4 md:flex lg:{side}-[4vw]")){
                                @if side=="left"{(icon(symbol,"h-6 w-6 text-white/90"))}
                                span class="relative block h-[116px] w-[220px] overflow-hidden rounded-2xl border border-white/10 shadow-2xl shadow-black/40 lg:h-[136px] lg:w-[264px]"{
                                    img alt="" sizes="264px" class="absolute inset-0 w-full h-full object-cover transition-transform duration-500 hover:scale-105";
                                }
                                @if side=="right"{(icon(symbol,"h-6 w-6 text-white/90"))}
                            }
                        }
                    }
                    div class="absolute inset-x-4 bottom-4 z-20 rounded-[1.75rem] border border-white/10 bg-black/75 p-3 shadow-2xl shadow-black/40 backdrop-blur-2xl sm:inset-x-8 sm:bottom-10 lg:inset-x-[4vw] lg:grid lg:min-h-[68px] lg:grid-cols-[minmax(260px,1fr)_auto_auto] lg:items-center lg:gap-6 lg:rounded-full lg:px-6 lg:py-2"{
                        label class="flex min-w-0 items-center gap-3 text-white/75"{
                            (icon("search","h-4 w-4 shrink-0"))span class="hidden text-sm font-semibold xl:inline"{"搜索"}
                            input id="photo-query" placeholder="搜索作品、描述、标签…" class="min-w-0 flex-1 bg-transparent text-sm text-white outline-none placeholder:text-white/35";
                            button hidden data-action="photo-clear" aria-label="清空搜索" class="ms-hit-target"{(icon("x","h-4 w-4"))}
                        }
                        (controls)
                    }
                }
                section id="gallery-archive" class="min-h-screen bg-[#fafaf8] px-4 py-20 text-gray-900 sm:px-6 lg:py-28"{
                    div class="mx-auto max-w-7xl"{
                        div class="mb-10 flex flex-col gap-6 border-b border-gray-200 pb-8 sm:flex-row sm:items-end sm:justify-between"{
                            div{p class="font-mono text-[10px] uppercase tracking-[0.4em] text-blue-600"{"Archive Index"}
                                h2 class="mt-3 text-3xl font-black tracking-tight sm:text-4xl"{"瀑布流"}}
                            p class="font-mono text-xs text-gray-400"{span id="gallery-count"{(images.len())}" / "(images.len())" WORKS"}
                        }
                        div class="mb-8 flex flex-wrap gap-2"{@for (tag,count) in tags.iter().take(12){
                            button data-action="photo-tag" data-tag=(tag){"#"(tag)" " span class="opacity-60"{(count)}}
                        }button hidden data-action="photo-reset" class="px-3 py-1.5 text-xs font-bold text-blue-600 hover:text-blue-700"{"清除筛选"}}
                        div hidden class="photo-empty py-28 text-center text-gray-500"{(empty_state())}
                        div id="photo-grid"{
                            @for (i,img) in images.iter().enumerate(){
                                figure data-action="open-photo" data-index=(i) class="group relative cursor-pointer overflow-hidden rounded-2xl bg-gray-100 animate-masonry-in" style=(format!("animation-delay:{}ms",(i*40).min(600))){
                @let ratio=match (img["width"].as_f64(),img["height"].as_f64()){(Some(w),Some(h))if w>0.&&h>0.=>w/h,_=>4./3.};
                img loading="lazy" sizes="(max-width: 640px) 50vw, (max-width: 1024px) 33vw, 25vw" srcset=[img["srcset"].as_str()] src=(source(img)) alt=(field(img,"title")) style=(format!("aspect-ratio:{ratio}")) class="w-full h-auto object-cover transition-all duration-700 group-hover:scale-[1.03]";
                button class="absolute inset-0 flex flex-col justify-end p-4 opacity-0 group-hover:opacity-100 transition-opacity duration-300" style="background:linear-gradient(to top,rgba(10,10,12,.72) 0%,transparent 55%)" aria-label=(format!("查看 {}",field(img,"title"))){
                span class="text-white font-bold text-sm truncate translate-y-2 group-hover:translate-y-0 transition-transform duration-300"{(field(img,"title"))}
                span class="flex items-center gap-2 mt-1 translate-y-2 group-hover:translate-y-0 transition-transform duration-300 delay-75"{span class="text-[9px] font-black uppercase tracking-widest text-white/50"{(field(img,"category"))}
                span class="flex items-center gap-1 text-[11px] font-bold text-[#c8a97e]"{(icon("heart","w-3 h-3"))span data-grid-count=""{(img["likes"])}}}}
                button data-action="grid-like" data-index=(i) aria-label="点赞" class="md:hidden absolute top-2.5 right-2.5 flex items-center gap-1 px-2 py-1 rounded-full backdrop-blur-md bg-black/30 text-[11px] font-bold text-white"{(icon("heart","w-3 h-3"))span data-grid-count=""{(img["likes"])}}
                span data-featured="" hidden[i!=0] class="absolute top-3 left-3 text-[9px] font-black uppercase tracking-[0.25em] text-blue-600 bg-white/90 backdrop-blur px-2 py-1 rounded-full"{"Featured"}
                                }
                            }
                        }
                    }
                }
                dialog id="photo-view" aria-label="图片预览"{
                    div class="absolute top-0 inset-x-0 z-20 flex items-center justify-between px-5 py-4 bg-gradient-to-b from-black/50 to-transparent"{
                        span id="photo-number" class="font-mono text-[11px] tracking-[0.35em] text-white/40 select-none"{}
                        div class="flex items-center gap-2"{@for (action,label,symbol) in [("zoom","缩放","maximize-2"),("details","信息 (i)","info"),("share","分享","share-2"),("dismiss","关闭","x")]{
                            button data-action=(action) title=(label) aria-label=(label) class="ms-hit-target p-3 rounded-full hover:bg-white/10"{(icon(symbol,"w-4 h-4"))}
                        }}
                    }
                    img id="photo-large" data-action="zoom" alt="" style="margin:auto;max-height:82vh;max-width:95vw;cursor:zoom-in;transition:transform .18s";
                    @for (action,side,label) in [("previous","left","上一张"),("following","right","下一张")]{
                        button data-action=(action) class=(format!("absolute top-1/2 {side}-6 rounded-full p-3 bg-black/30 hover:bg-white/10")) aria-label=(label){(icon(&format!("chevron-{side}"),"size-6"))}
                    }
                    div class="absolute bottom-0 inset-x-0 px-6 py-4 bg-gradient-to-t from-black/60 to-transparent"{
                        strong id="photo-name"{}p hidden id="photo-details"{}(like())
                    }
                }
            }
        },
    )
}
fn like() -> Markup {
    html! {button data-action="photo-like" aria-label="点赞" class="ms-spark-host pointer-events-auto mt-5 inline-flex items-center gap-2 text-sm text-white/85 transition-colors hover:text-white"{(icon("heart","h-5 w-5"))span{}}}
}
fn empty_state() -> Markup {
    html! {p class="text-lg font-bold"{"没有匹配的图片"}button data-action="photo-reset" class="mt-4 text-sm font-bold text-blue-400 hover:text-blue-300"{"清除筛选条件"}}
}
