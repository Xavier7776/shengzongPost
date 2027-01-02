use super::*;
pub async fn work(State(pool): State<PgPool>) -> Result<Html<String>> {
    let projects = data::list(&pool, "getEnabledProjects").await?;
    let projects = rows(&projects);
    page(
        "/work",
        "个人项目 - MindStack",
        html! {
            div class="max-w-6xl mx-auto px-6 py-24 animate-in"{

                section class="mb-24"{ (heading("个人项目",true))
                    div class="grid grid-cols-1 lg:grid-cols-3 gap-10 items-start"{
                        div class="lg:col-span-2"{
                            p class="text-lg text-gray-600 leading-relaxed mb-6"{"我是 "
                                span class="font-black text-gray-900"{"Xavier"} "，一名专注于"
                                span class="text-blue-600 font-bold"{" AI Agent 工程"} "的开发者，擅长构建"
                                span class="text-blue-600 font-bold"{" Agentic RAG 系统"} "、"
                                span class="text-blue-600 font-bold"{"多智能体协作"} "与"
                                span class="text-blue-600 font-bold"{"长期记忆架构"} "。以下是我近期的代表项目。"}
                            div class="flex flex-wrap gap-3"{
                                a href="https://github.com/Xavier7776" target="_blank" rel="noopener noreferrer" class="inline-flex items-center gap-2 bg-gray-900 hover:bg-gray-800 text-white text-sm font-bold px-5 py-2.5 rounded-xl transition-colors"{ (icon("github","w-4 h-4")) "GitHub 主页"}
                                a href="mailto:leonidasholya@gmail.com" class="inline-flex items-center gap-2 bg-blue-600 hover:bg-blue-700 text-white text-sm font-bold px-5 py-2.5 rounded-xl transition-colors shadow-lg shadow-blue-600/20"{ (icon("mail","w-4 h-4")) "联系我"} } }
                        div class="space-y-3"{ (abilities()) } } }
                (marquee(projects))
                section class="space-y-12"{
                    div class="flex items-baseline justify-between"{
                        h2 class="text-xl font-black text-gray-900 tracking-tight"{"代表作品"}
                        span class="text-xs text-gray-400 font-semibold"{"共 "(projects.len())" 个项目"}
                    }
                    (accordion(projects))
                    @for (i,p) in projects.iter().enumerate(){(card(p,i))}
                }

                section class="mt-24 pt-16 border-t border-gray-100 text-center"{
                    h2 class="text-2xl md:text-3xl font-black text-gray-900 mb-4 tracking-tight"{"想了解更多细节？"}
                    p class="text-gray-500 leading-relaxed mb-8 max-w-xl mx-auto"{"欢迎浏览我的技术博客，或直接邮件联系 —— 我会在 24 小时内回复。"}
                    div class="flex items-center justify-center gap-3 flex-wrap"{
                        a href="/blog" class="inline-flex items-center gap-2 bg-gray-900 hover:bg-gray-800 text-white text-sm font-bold px-6 py-3 rounded-xl transition-colors"{"浏览博客" (icon("arrow-right","w-4 h-4")) }
                        a href="/projects#contact" class="inline-flex items-center gap-2 bg-blue-600 hover:bg-blue-700 text-white text-sm font-bold px-6 py-3 rounded-xl transition-all active:scale-95 shadow-lg shadow-blue-600/20 group"{ (icon("send","w-4 h-4 group-hover:translate-x-1 group-hover:-translate-y-1 transition-transform")) "开始合作"} } }
            }
        },
    )
}
fn card(p: &Value, i: usize) -> Markup {
    let name = field(p, "name");
    let cover = media(field(p, "cover_image"));
    let href = format!("/work/{}", segment(field(p, "slug")));
    let first = format!(
        "relative aspect-[16/10] rounded-2xl overflow-hidden bg-gray-100 group lg:order-{}",
        1 + i % 2
    );
    let second = format!("flex flex-col lg:order-{}", 2 - i % 2);
    html! {div class="transition-all duration-1000" data-reveal style=(format!("transition-delay:{}ms",i*120)){
    article class="group grid grid-cols-1 lg:grid-cols-2 gap-8 lg:gap-12 items-center bg-white ms-nested-work ms-surface overflow-hidden border border-gray-100/80 shadow-sm hover:shadow-lg hover:-translate-y-0.5 transition-all duration-300 p-6 lg:p-8"{
        a href=(&href) class=(first){ @if !cover.is_empty(){picture{
            @if let Some(set)=COVERS.get().and_then(|m|m.get(cover)){source type="image/avif" sizes="(max-width: 1024px) 100vw, 50vw" srcset=(set);}
            img src=(cover) alt=(name) loading="lazy" class="absolute inset-0 w-full h-full object-cover transition-transform duration-700 group-hover:scale-105";
        }}
            div class="absolute top-4 right-4 bg-white/90 backdrop-blur-sm px-3 py-1 rounded-lg text-xs font-black text-gray-700 tracking-wider"{ (field(p,"year")) }
            div class="absolute inset-0 bg-black/0 group-hover:bg-black/20 transition-colors duration-300 flex items-center justify-center"{
                span class="opacity-0 group-hover:opacity-100 transition-opacity duration-300 bg-white/90 backdrop-blur-sm px-4 py-2 rounded-xl text-xs font-black text-gray-900 flex items-center gap-1.5"{ (icon("arrow-right","w-3.5 h-3.5")) "查看详情"} } }
        div class=(second){
            a href=(&href) class="group/text"{
                h3 class="text-2xl lg:text-3xl font-black text-gray-900 mb-2 tracking-tight group-hover/text:text-blue-600 transition-colors"{ (name) }
                p class="text-blue-600 font-bold text-sm mb-4 tracking-wide"{ (field(p,"tagline")) }
                p class="text-gray-600 leading-relaxed mb-5 text-sm lg:text-base"{ (field(p,"description")) } }    (tags(p,true))
            div class="flex items-center gap-3 mt-auto"{
                a href=(&href) class="inline-flex items-center gap-2 bg-gray-900 hover:bg-gray-800 text-white text-sm font-bold px-5 py-2.5 rounded-xl transition-colors"{ (icon("arrow-right","w-4 h-4")) "查看详情"}  (links(p,true)) } } }}}
}

fn marquee(projects: &[Value]) -> Markup {
    let mut stack = Vec::<&str>::new();
    for p in projects {
        for item in rows(&p["tech_stack"]) {
            if let Some(s) = item.as_str().map(str::trim).filter(|s| !s.is_empty())
                && !stack.contains(&s)
            {
                stack.push(s);
            }
        }
    }
    html! {
        @if stack.len() >= 4 {
            div class="mb-14 ms-marquee ms-edge-fade" aria-label="常用技术栈"{
                div class="ms-marquee-track"{
                    div class="ms-marquee-group"{
                        @for item in &stack { span class="ms-marquee-pill"{(item)} }
                    }
                    div class="ms-marquee-group" aria-hidden="true"{
                        @for item in &stack { span class="ms-marquee-pill"{(item)} }
                    }
                }
            }
        }
    }
}
fn accordion(projects: &[Value]) -> Markup {
    let featured: Vec<&Value> = projects
        .iter()
        .filter(|p| !media(field(p, "cover_image")).is_empty())
        .take(5)
        .collect();
    html! {
        @if featured.len() >= 3 {
            div class="ms-accordion" aria-label="精选项目手风琴"{
                @for p in featured {
                    @let name = field(p, "name");
                    @let cover = media(field(p, "cover_image"));
                    @let href = format!("/work/{}", segment(field(p, "slug")));
                    a href=(href) class="ms-accordion-item"{
                        picture{
                            @if let Some(set)=COVERS.get().and_then(|m|m.get(cover)){
                                source type="image/avif" sizes="(max-width: 767px) 74vw, 40vw" srcset=(set);
                            }
                            img src=(cover) alt=(name) loading="lazy";
                        }
                        div class="ms-accordion-caption"{
                            strong{(name)}
                            span{(field(p, "year"))}
                        }
                    }
                }
            }
        }
    }
}
fn abilities() -> Markup {
    html! {@for (symbol,title,desc) in [
        ("code-xml","全栈与原生架构","Rust / Axum / WebAssembly / PostgreSQL"),
        ("sparkles","AI Agent 工程","多智能体编排 / 长期记忆 / 工具调用"),
        ("rocket","性能与交互体验","纯原生 SSR / Wasm 动效 / 零运行时依赖")]{
        div class="flex items-start gap-3 bg-white rounded-2xl border border-gray-100 p-4 hover:shadow-md transition-shadow"{
            div class="w-9 h-9 rounded-xl bg-blue-50 flex items-center justify-center flex-shrink-0"{(icon(symbol,"w-4.5 h-4.5 text-blue-600"))}
            div class="min-w-0"{p class="text-sm font-black text-gray-900"{(title)}p class="text-xs text-gray-500 leading-relaxed"{(desc)}}
        }
    }}
}
fn tags(p: &Value, card: bool) -> Markup {
    let tech = rows(&p["tech_stack"]);
    let href = format!("/work/{}", segment(field(p, "slug")));
    html! {@if !tech.is_empty(){
        @if !card{h2 class="text-xs font-black text-gray-400 uppercase tracking-widest mb-3 flex items-center gap-1.5"{(icon("layers","w-3.5 h-3.5"))"技术栈"}}
        div class=(if card{"flex flex-wrap gap-2 mb-6"}else{"flex flex-wrap gap-2"}){
            @for item in tech.iter().take(if card{3}else{tech.len()}){
                span class=(if card{"text-[11px] font-bold bg-gray-50 text-gray-600 px-2.5 py-1 rounded-md border border-gray-100"}else{"text-xs font-bold bg-white text-gray-700 px-3 py-1.5 rounded-lg border border-gray-200 shadow-sm"}){(item.as_str().unwrap_or_default())}
            }
            @if card&&tech.len()>3{a href=(href) class="text-[11px] font-bold bg-blue-50 text-blue-600 px-2.5 py-1 rounded-md border border-blue-100 hover:bg-blue-100 transition-colors"{"+"(tech.len()-3)}}
        }
    }}
}
fn links(p: &Value, card: bool) -> Markup {
    html! {@for (key,label,symbol,style,mini) in [
        ("demo_url","在线预览","external-link","bg-blue-600 hover:bg-blue-700 text-white shadow-lg shadow-blue-600/20","text-blue-600 hover:text-blue-700"),
        ("github_url",if card{"源码"}else{"GitHub"},"github","bg-gray-100 hover:bg-gray-200 text-gray-700","text-gray-600 hover:text-gray-900")]{
        @let url=media(field(p,key));
        @if !url.is_empty(){
            a href=(url) target="_blank" rel="noopener noreferrer" class=(if card{format!("inline-flex items-center gap-2 text-sm font-bold px-5 py-2.5 rounded-xl transition-colors {style}")}else{format!("flex items-center gap-1.5 text-xs font-bold {mini}")}){
                (icon(symbol,if card{"w-4 h-4"}else{"w-3.5 h-3.5"}))(label)
            }
        }
    }}
}
async fn load(pool: &PgPool, slug: &str) -> Result<Value> {
    sqlx::query_scalar("SELECT to_jsonb(p) FROM projects p WHERE enabled AND slug=$1")
        .bind(slug)
        .fetch_optional(pool)
        .await?
        .ok_or_else(missing)
}
pub async fn project(
    State(pool): State<PgPool>,
    Param(slug): Param<String>,
) -> Result<Html<String>> {
    let p = load(&pool, &slug).await?;
    let name = field(&p, "name");
    let body = field(&p, "content").trim();
    let path = format!("/work/{}", segment(&slug));
    let mut files = rows(&p["attachments"]).to_vec();
    if !body.is_empty() || asset::markdown(&p).is_some() {
        let stem = asset::markdown(&p)
            .map(|file| field(file, "filename"))
            .map(|name| &name[..name.len() - 3])
            .unwrap_or(name);
        files.insert(
            0,
            json!({"url":format!("{path}/pdf"),"filename":format!("{stem}.pdf")}),
        );
    }
    let suggestions = related::related(&pool, &p, true)
        .await
        .unwrap_or_else(|_| empty());
    detail(
        &path,
        &format!("{name} - MindStack"),
        html! {
            div class="min-h-screen ms-dvh bg-[#FAFAF8]"{
                div id="progress" class="fixed top-0 left-0 w-full h-1 bg-blue-600 origin-left z-50" style="transform:scaleX(0)"{}
                header class="max-w-3xl mx-auto px-6 pt-12 pb-10"{
                    div class="flex items-center justify-between mb-10"{
                        a href="/work" class="flex items-center gap-2 text-gray-600 hover:text-gray-900 text-sm font-bold transition-colors"{(icon("arrow-left","w-4 h-4"))"返回作品集"}
                        div class="flex items-center gap-3"{(links(&p,false))}
                    }
                    @if let Some(year)=p["year"].as_str().filter(|s|!s.is_empty()){div class="flex items-center gap-1.5 text-xs font-bold text-gray-400 mb-3"{(icon("calendar","w-3.5 h-3.5"))(year)}}
                    h1 class="text-3xl md:text-4xl font-black text-gray-900 tracking-tight mb-3 leading-tight"{(name)}
                    @if !field(&p,"tagline").is_empty(){p class="text-lg text-blue-600 font-bold mb-5"{(field(&p,"tagline"))}}
                    @if !field(&p,"description").is_empty(){p class="text-gray-600 leading-relaxed mb-8"{(field(&p,"description"))}}
                    @if !rows(&p["highlights"]).is_empty(){
                        div class="mb-8"{
                            h2 class="text-xs font-black text-gray-400 uppercase tracking-widest mb-3"{"核心亮点"}
                            ul class="space-y-2"{@for item in rows(&p["highlights"]){
                                li class="flex items-start gap-2 text-sm text-gray-700"{(icon("circle-check-big","w-4 h-4 text-blue-500 flex-shrink-0 mt-0.5"))div class="prose-inline"{(content::render(item.as_str().unwrap_or_default(),true))}}
                            }}
                        }
                    }
                    (tags(&p,false))
                }
                @if !body.is_empty()||!files.is_empty(){
                    div class="relative max-w-3xl mx-auto px-6 pb-24"{
                        aside hidden id="work-toc" class="hidden xl:block fixed top-32 right-8 w-56 z-30 transition-opacity duration-300"{
                            h3 class="text-xs font-black text-gray-400 uppercase tracking-widest mb-3"{"目录"}
                            nav class="space-y-1.5 border-l border-gray-200 max-h-[60vh] overflow-y-auto"{}
                        }
                        article class="prose prose-gray max-w-none"{(content::render(body,true))}
                        (content::attachments(&files))
                    }
                }
                div class="mx-auto max-w-3xl px-6"{(suggestions)}
                div class="border-t border-gray-100 bg-white"{
                    div class="max-w-6xl mx-auto px-6 py-10 flex items-center justify-between"{
                        a href="/work" class="flex items-center gap-2 text-sm font-bold text-gray-600 hover:text-gray-900 transition-colors"{(icon("arrow-left","w-4 h-4"))"返回作品集"}
                        a href="/projects" class="flex items-center gap-2 text-sm font-bold text-gray-600 hover:text-gray-900 transition-colors"{"关于我"}
                    }
                }
            }
        },
        &p,
    )
}

pub async fn print(State(pool): State<PgPool>, Param(slug): Param<String>) -> Result<Html<String>> {
    let p = load(&pool, &slug).await?;
    let content = asset::read(&p).await;
    let body = content
        .as_deref()
        .unwrap_or_else(|| field(&p, "content"))
        .trim();
    if body.is_empty() {
        return Err(missing());
    }
    let title = body
        .lines()
        .find_map(|s| s.strip_prefix("# "))
        .unwrap_or(field(&p, "name"));
    Ok(Html(html!{
        (maud::DOCTYPE) html lang="zh"{
            head{
                meta charset="utf-8";meta name="viewport" content="width=device-width, initial-scale=1";
                title{(title)}link rel="stylesheet" href=(asset_path("site.css"));link rel="stylesheet" href=(asset_path("fonts.css"));link rel="stylesheet" href=(asset_path("print.css"));
                script type="module" src=(asset_path("site.js")){}
            }
            body{(crate::layout::pointer_glow())div class="pdf-page-body"{
                div class="toolbar"{
                    div class="toolbar-left"{(icon("file-text","w-5 h-5 text-blue-600"))div{p class="toolbar-title"{(title)}p class="toolbar-hint"{"PDF 预览 · 点击右侧按钮打印或另存为 PDF"}}}
                    div class="toolbar-right"{
                        div class="font-size-controls" title="调节正文字号"{
                            button class="font-size-btn" data-action="shrink" aria-label="缩小字号"{(icon("minus","w-3 h-3"))span style="font-size:12px"{"A"}}
                            span class="font-size-value"{"16"}
                            button class="font-size-btn" data-action="grow" aria-label="放大字号"{span style="font-size:15px"{"A"}(icon("plus","w-3 h-3"))}
                        }
                        button data-action="print" class="download-btn"{(icon("printer","w-4 h-4"))"打印"}
                    }
                }
                div class="tip-bar"{(icon("printer","w-3.5 h-3.5 flex-shrink-0"))span{"点击「打印」后，在弹出的打印对话框中将" strong{"「目标」"}"选择为" strong{"「另存为 PDF」"}"，然后点击保存即可。"}}
                div class="content-layout"{
                    aside hidden id="print-toc" class="toc-sidebar"{p class="toc-title"{"目录"}nav class="toc-nav"{}}
                    div class="print-root"{div class="print-body" style="font-size:16px"{(content::render(body,true))}}
                }
                div class="print-footer"{span class="print-footer-title"{(title)}span class="print-footer-date"{(chrono::Utc::now().date_naive())}}
            }}
        }
    }.into_string()))
}
