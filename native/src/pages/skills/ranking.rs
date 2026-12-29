use super::*;

fn number(item: &Value, key: &str) -> u64 {
    item[key].as_u64().unwrap_or_default()
}
fn compact(n: u64) -> String {
    if n >= 1000 {
        format!("{:.1}k", n as f64 / 1000.)
    } else {
        n.to_string()
    }
}
fn color(language: &str) -> &'static str {
    match language {
        "TypeScript" => "#3b82f6",
        "JavaScript" => "#facc15",
        "Python" => "#22c55e",
        "Rust" | "Svelte" => "#f97316",
        "Go" => "#06b6d4",
        "Java" => "#ef4444",
        "C++" => "#ec4899",
        "C" => "#6b7280",
        "Ruby" => "#f87171",
        "PHP" => "#a855f7",
        "Swift" => "#fb923c",
        "Kotlin" => "#c084fc",
        "Dart" => "#22d3ee",
        "Scala" => "#dc2626",
        "Shell" => "#9ca3af",
        "HTML" => "#fdba74",
        "CSS" => "#60a5fa",
        "Vue" => "#34d399",
        _ => "#94a3b8",
    }
}
fn percent(i: u64, max: u64) -> f64 {
    100. * i as f64 / max.max(1) as f64
}
fn sector(start: f64, sweep: f64) -> String {
    let point = |degrees: f64, r: f64| {
        let a = degrees.to_radians();
        format!("{:.4},{:.4}", 70. + r * a.cos(), 70. - r * a.sin())
    };
    let big = u8::from(sweep > 180.);
    let end = start + sweep;
    format!(
        "M {} A 65,65,0,{big},0,{} L {} A 38,38,0,{big},1,{} Z",
        point(start, 65.),
        point(end, 65.),
        point(end, 38.),
        point(start, 38.)
    )
}
fn charts(items: &[Value], label: &str, maximum: u64) -> Markup {
    let sum = |key: &str| items.iter().map(|v| number(v, key)).sum::<u64>();
    let mut langs = Vec::<(&str, u64)>::new();
    for lang in items
        .iter()
        .map(|v| field(v, "language"))
        .filter(|s| !s.is_empty())
    {
        if let Some((_, count)) = langs.iter_mut().find(|(s, _)| *s == lang) {
            *count += 1
        } else {
            langs.push((lang, 1))
        }
    }
    let kpis = [
        (
            "项目总数",
            items.len().to_string(),
            "trophy",
            "amber",
            "text-amber-500",
        ),
        (
            "总 Stars",
            compact(sum("stars")),
            "star",
            "blue",
            "text-blue-600",
        ),
        (
            "总 Forks",
            compact(sum("forks")),
            "git-fork",
            "emerald",
            "text-emerald-600",
        ),
        (
            "语言种类",
            langs.len().to_string(),
            "code-xml",
            "violet",
            "text-violet-600",
        ),
    ];
    langs.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    langs.truncate(8);
    let total: u64 = langs.iter().map(|(_, n)| *n).sum();
    let gap = if langs.len() > 1 { 2. } else { 0. };
    let sweep = 360. - gap * langs.len() as f64;
    let mut offset = 0.;
    let shown = items.len().min(10);
    let interval = 240. / shown.max(1) as f64;
    let step = 10f64.powf((maximum.max(1) as f64).log10().floor() - 1.);
    let ceiling = ((maximum as f64 / step).ceil() * step).max(1.);

    html! {div class="mb-10 space-y-4"{
        div class="grid grid-cols-2 md:grid-cols-4 gap-4"{
            @for (k,value,symbol,bg,fg) in kpis{
                div class=(format!("relative overflow-hidden rounded-2xl border border-{bg}-100 bg-gradient-to-br from-{bg}-50 to-{bg}-50/50 p-5")){
                    div class="flex items-start justify-between mb-3"{
                        span class="text-[10px] font-bold tracking-widest uppercase text-gray-500"{(k)}
                        (icon(symbol,&format!("w-4 h-4 {fg}")))
                    }
                    div class=(format!("text-2xl font-black tabular-nums {fg}")){(value)}
                    @if label=="Star 增速"&&k=="总 Stars"&&sum("stars_gained")>0{div class="text-[10px] text-emerald-600 mt-1 font-mono"{"+"(compact(sum("stars_gained")))" 增量"}}
                }
            }
        }
        div class="grid grid-cols-1 lg:grid-cols-5 gap-4"{
            div class="lg:col-span-2 rounded-2xl border border-gray-100 bg-white p-6 shadow-sm"{
                div class="flex items-center justify-between mb-4"{h3 class="text-sm font-bold text-gray-900"{"语言分布"}span class="text-[10px] text-gray-400 font-mono"{(label)}}
                @if langs.is_empty(){div class="h-[140px] flex items-center justify-center text-xs text-gray-400"{"暂无数据"}}
                @else{div class="flex items-center gap-4"{
                    svg width="140" height="140" viewBox="0 0 140 140" role="img" aria-label="语言分布"{
                        @for (name,n) in &langs{
                            @let length=(sweep*(*n as f64)/total.max(1) as f64).min(359.9999);
                            path d=(sector(offset,length)) fill=(color(name)) stroke="none"{title{(name)" "(n)}}
                            @let _= {offset+=length+gap;};
                        }
                    }
                    div class="flex-1 space-y-1.5 min-w-0"{@for (lang,n) in langs{div class="flex items-center gap-2 text-xs"{
                        span class="w-2 h-2 rounded-full flex-shrink-0" style=(format!("background:{}",color(lang))){}span class="text-gray-700 truncate flex-1"{(lang)}span class="text-gray-400 font-mono tabular-nums"{(n)}
                    }}}
                }}
            }
            div class="lg:col-span-3 rounded-2xl border border-gray-100 bg-white p-6 shadow-sm"{
                div class="flex items-center justify-between mb-4"{h3 class="text-sm font-bold text-gray-900"{"Top 10 Stars 排行"}span class="text-[10px] text-gray-400 font-mono"{(label)}}
                div style="width:100%;height:240px;overflow:hidden"{
                    svg width="100%" height="240" role="img" aria-label="Stars 排行"{
                    @for (i,item) in items.iter().take(10).rev().enumerate(){
                        @let stars=number(item,"stars");
                        @let y=(i as f64+0.5)*interval;
                        @let frac=stars as f64/ceiling;
                        @let name=field(item,"full_name").split('/').next_back().unwrap_or_default();
                        g{
                        title{(name)" · "(digits(stars))" ★"}
                        text fill="#6b7280" font-size="11" text-anchor="end" x="102" y=(y){tspan x="102" dy="0.355em"{(name)}}
                        svg x="110" width="100%" height="240" style="overflow:hidden"{
                        rect x="-4" y=(y-0.4*interval) height=(interval*0.8) rx="4" fill=(color(field(item,"language"))) style=(format!("width:calc({}% - {}px + 4px)",100.*frac,122.*frac)){}
                        }}
                    }}
                }
            }
        }
    }}
}
fn card(item: &Value, max: u64) -> Markup {
    let rank = number(item, "rank");
    let stars = number(item, "stars");
    let gain = number(item, "stars_gained");
    let name = field(item, "full_name");
    let avatar = media(field(item, "owner_avatar"));
    let link = media(field(item, "html_url"));
    let (tone, fg, symbol, label, bar) = match rank {
        1 => (
            "amber",
            "text-amber-500",
            "crown",
            "冠军",
            "from-amber-400 to-yellow-500",
        ),
        2 => (
            "slate",
            "text-slate-400",
            "medal",
            "亚军",
            "from-slate-300 to-slate-400",
        ),
        3 => (
            "orange",
            "text-orange-500",
            "award",
            "季军",
            "from-orange-400 to-orange-500",
        ),
        _ => (
            "gray",
            "text-gray-300",
            "",
            "",
            "from-blue-400 to-violet-400",
        ),
    };
    let top = rank <= 3;
    let glow = match rank {
        1 => "shadow-[0_8px_30px_-8px_rgba(251,191,36,0.25)]",
        2 => "shadow-[0_8px_24px_-10px_rgba(148,163,184,0.2)]",
        _ => "shadow-[0_8px_24px_-10px_rgba(251,146,60,0.2)]",
    };
    let desc = if field(item, "description").is_empty() {
        "No description"
    } else {
        field(item, "description")
    };
    let lang = field(item, "language");
    let lang_style = format!("background:{}", color(lang));
    let progress = format!("width:{}%", percent(stars, max).max(2.));

    let count = html! {div class="flex items-center gap-1 text-xs text-amber-500 font-bold tabular-nums"{(icon("star","w-3 h-3 fill-amber-400 text-amber-400"))(compact(stars))}};
    let growth = html! {@if item["period"]=="growth"&&gain>0{span class="flex items-center gap-1 text-xs font-bold text-emerald-600 bg-emerald-50 border border-emerald-100 px-2 py-1 rounded-lg"{(icon("trending-up","w-3 h-3"))"+"(compact(gain))}}};
    html! {div data-card[top]{
        a href=(link) aria-label=(name) target="_blank" rel="noopener noreferrer" class="group block h-full"{
            article class=(if top{format!("relative overflow-hidden rounded-2xl border border-{tone}-200 {glow} bg-gradient-to-br from-{tone}-50/80 via-white to-white p-6 h-full flex flex-col")}else{"relative overflow-hidden rounded-xl border border-gray-100 bg-white hover:border-gray-200 hover:shadow-sm transition-all duration-200 p-4".into()}){
                @if top{
                    div class="flex items-start justify-between mb-4"{div class="flex items-center gap-3"{
                        div class="flex flex-col items-center"{(icon(symbol,&format!("w-6 h-6 {fg} mb-1")))span class=(format!("text-3xl font-black tabular-nums {fg}")){(format!("{rank:02}"))}}
                        div class="h-12 w-px bg-gray-200"{}
                        div class="flex items-center gap-2"{@if !avatar.is_empty(){img class="w-9 h-9 rounded-full border border-gray-100" src=(avatar) alt=(name);}
                        div{div class="text-[10px] text-gray-400 font-mono"{(label)}div class="text-[10px] text-gray-400"{(name.split('/').next().unwrap_or_default())}}}
                    }(growth)}
                    h3 class=(format!("text-lg font-black text-gray-900 mb-2 leading-snug transition-colors group-hover:text-{tone}-600")){(name.split('/').nth(1).unwrap_or(name))}
                    p class="text-sm text-gray-500 leading-relaxed mb-4 flex-1 line-clamp-2"{(desc)}
                    div class="mb-3"{
                        div class="flex items-center justify-between text-[10px] text-gray-400 font-mono mb-1.5"{span{"STARS"}span class="text-amber-500 font-bold"{(compact(stars))}}
                        div class="h-1.5 bg-gray-100 rounded-full overflow-hidden"{div class=(format!("h-full bg-gradient-to-r {bar} rounded-full transition-all duration-1000")) style=(progress){}}}
                    div class="flex items-center gap-3 text-xs text-gray-400 pt-3 border-t border-gray-100"{
                        @if !lang.is_empty(){span class="flex items-center gap-1.5"{span class="w-2.5 h-2.5 rounded-full" style=(lang_style){}(lang)}}
                        span class="flex items-center gap-1"{(icon("git-fork","w-3 h-3"))(compact(number(item,"forks")))}
                        span class="ml-auto flex items-center gap-1 text-gray-300 group-hover:text-blue-400 transition-colors"{(icon("external-link","w-3 h-3"))}}
                }@else{
                    div class="flex items-center gap-4"{
                        div class="flex-shrink-0 w-10 text-center text-xl font-black text-gray-300 tabular-nums group-hover:text-gray-500 transition-colors"{(format!("{rank:02}"))}
                        @if !avatar.is_empty(){img class="w-8 h-8 rounded-full border border-gray-100 flex-shrink-0" src=(avatar) alt=(name);}
                        div class="flex-1 min-w-0"{h3 class="text-sm font-bold text-gray-900 truncate group-hover:text-blue-600 transition-colors"{(name)}p class="text-xs text-gray-400 leading-relaxed line-clamp-2 mt-0.5"{(desc)}}
                        div class="flex items-center gap-3 flex-shrink-0"{(growth)(count)@if !lang.is_empty(){span class="hidden md:block w-2 h-2 rounded-full flex-shrink-0" style=(lang_style) title=(lang){}}}
                    }
                    @if !rows(&item["topics"]).is_empty(){div class="flex flex-wrap gap-1 mt-2 ml-14"{@for tag in rows(&item["topics"]).iter().take(4){span class="text-[9px] font-medium px-1.5 py-0.5 rounded bg-gray-50 text-gray-400 border border-gray-100"{(tag.as_str().unwrap_or_default())}}}
                }
                div class="mt-3 h-0.5 bg-gray-100 rounded-full overflow-hidden"{div class=(format!("h-full bg-gradient-to-r {bar} rounded-full transition-all duration-1000")) style=(progress){}}}
            }
        }
    }}
}
pub(super) fn render(items: &[Value], period: &str) -> Result<Markup> {
    if items.is_empty() {
        return Ok(
            html! {div class="flex flex-col items-center py-20 gap-3 text-gray-400"{(icon("chart-column","w-10 h-10 opacity-30"))p class="text-sm"{"暂无数据，等待下次爬取…"}p class="text-xs text-gray-300"{"每 3 天自动更新一次"}}},
        );
    }
    let rank = run("trending.rank", &json!(items))?;
    let max = number(&rank, "max");
    let label = match period {
        "weekly" => "每周热门",
        "growth" => "Star 增速",
        _ => "每日热门",
    };
    let stamp = chrono::DateTime::parse_from_rfc3339(field(&items[0], "crawled_at"))
        .ok()
        .map(|t| {
            t.with_timezone(&chrono::FixedOffset::east_opt(28800).unwrap())
                .format("%Y/%m/%d")
                .to_string()
        })
        .unwrap_or_default();
    Ok(html! {
        div class="flex items-center justify-between mb-6"{
            p class="text-xs text-gray-400 font-mono flex items-center gap-2"{span class="text-gray-300"{"更新于"}(stamp) span class="text-gray-200 mx-1"{"·"}span class="text-gray-500"{"共 "(items.len())" 个项目"}}
            span class="text-[10px] font-bold tracking-widest uppercase text-blue-600 bg-blue-50 border border-blue-100 px-2.5 py-1 rounded-md"{(label)}
        }
        (charts(items,label,max))
        @for (key,classes) in [("top","grid grid-cols-1 md:grid-cols-3 gap-4"),("others","space-y-2")]{
            @let group=rows(&rank[key]);
            @if !group.is_empty(){
                div class=(if key=="top"{"mb-6"}else{""}){
                    div class="flex items-center gap-2 mb-4"{
                        div class=(if key=="top"{"w-1 h-4 bg-amber-400 rounded-full"}else{"w-1 h-4 bg-blue-500 rounded-full"}){}
                        h2 class="text-xs font-black tracking-widest uppercase text-gray-500"{
                            @if key=="top"{"Top 3 领奖台"}@else{"排行榜 · #"(items[group[0].as_u64().unwrap() as usize]["rank"])" - #"(items[group[group.len()-1].as_u64().unwrap() as usize]["rank"])}
                        }
                    }
                    div class=(classes){@for index in group{(card(&items[index.as_u64().unwrap() as usize],max))}}
                }
            }
        }
    })
}
