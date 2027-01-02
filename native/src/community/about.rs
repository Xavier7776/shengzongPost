use super::*;
use crate::layout::{icon, media, segment};
use maud::html;
pub(super) async fn about_page(db: &PgPool, v: &Value) -> Result<Response> {
    let stats:Value=sqlx::query_scalar("SELECT jsonb_build_array((SELECT COUNT(*) FROM posts WHERE published),(SELECT COALESCE(SUM(view_count),0) FROM posts WHERE published),(SELECT COUNT(*) FROM post_reactions WHERE type='like'),(SELECT COUNT(*) FROM comments WHERE status='approved'))").fetch_one(db).await?;
    let email: String =
        sqlx::query_scalar("SELECT COALESCE((SELECT email FROM users WHERE id=1),'')")
            .fetch_one(db)
            .await?;
    let posts: Vec<Value>=sqlx::query_scalar("SELECT to_jsonb(p) FROM (SELECT slug,title,excerpt,tags,to_char(created_at AT TIME ZONE 'Asia/Shanghai','YYYY/MM/DD') AS created_at,view_count FROM posts WHERE published ORDER BY created_at DESC LIMIT 2) p").fetch_all(db).await?;
    let gallery = data::list(db, "getAllGalleryImages").await?;
    let name = field(v, "name");
    let avatar=v["avatar"].as_str().unwrap_or("https://test.fukit.cn/autoupload/f/T92c4TLzNe5wsXnw_T86nFaMnouKReN3spbQz7x5YEI/20260419/Es8n/940X940/%E5%BE%AE%E4%BF%A1%E5%9B%BE%E7%89%87_2026-04-19_105422_293.jpg");
    Ok(layout::page("/projects",&format!("{name} · 关于我"),html!{
    div class="max-w-6xl mx-auto px-6 py-24 animate-in"{
        (layout::heading("关于我",true))
        div class="grid grid-cols-1 lg:grid-cols-3 gap-20"{
        div class="lg:col-span-1"{div class="lg:sticky lg:top-32 space-y-12"{
        div{
            div class="w-32 h-32 rounded-3xl bg-gray-200 mb-8 overflow-hidden transform transition-all duration-700 hover:rotate-6 hover:scale-110 shadow-xl border-4 border-white relative"{img src=(avatar) alt=(name) class="absolute inset-0 w-full h-full object-cover";}
            h3 class="text-2xl font-black mb-2"{(name)}p class="text-gray-500 font-medium mb-2"{(field(v,"title"))}
            @if !field(v,"motto").is_empty(){p class="text-gray-400 text-sm italic flex items-center gap-1 mb-4"{(icon("quote","w-3 h-3 text-gray-300"))(field(v,"motto"))}}
            p class="text-gray-600 leading-relaxed mb-8"{(field(v,"bio"))}
            @if !rows(&v["tech_stack"]).is_empty(){div class="flex flex-wrap gap-2 mb-6"{@for skill in rows(&v["tech_stack"]){span class="px-2.5 py-1 bg-blue-50 text-blue-600 rounded-lg text-xs font-semibold"{(skill.as_str().unwrap_or_default())}}}}
            div class="space-y-4"{
            @if !email.is_empty(){a class="flex items-center text-gray-500 text-sm font-medium hover:text-blue-600 transition-colors" href=(format!("mailto:{email}")){(icon("mail","w-4 h-4 mr-3 text-blue-600"))(email)}}
            @for (k,symbol,style) in [("github_url","github","flex items-center text-gray-500 text-sm font-medium hover:text-blue-600 transition-colors"),("twitter_url","twitter","flex items-center text-gray-500 text-sm font-medium hover:text-blue-600 transition-colors"),("website","link-2","flex items-center text-gray-500 text-sm font-medium hover:text-blue-600 transition-colors")]{
                @if let Some(link)=v[k].as_str(){
                    @let short=link.split_once("://").map(|(_,s)|s).unwrap_or(link);
                    @let label=match k{"github_url"=>short.trim_start_matches("www.").trim_start_matches("github.com/").to_string(),"twitter_url"=>format!("@{}",short.rsplit('/').next().unwrap_or(short)),_=>short.to_string()};
                    a href=(link) class=(style) target="_blank" rel="noopener noreferrer"{(icon(symbol,"w-4 h-4 mr-3 text-blue-600"))(label)}
                }}
            div class="flex items-center text-gray-500 text-sm font-medium"{(icon("map-pin","w-4 h-4 mr-3 text-blue-600"))(field(v,"location"))}
            }
        }
        a href="#contact" class="w-full bg-blue-600 text-white py-4 rounded-2xl font-bold flex items-center justify-center gap-2 hover:bg-blue-700 transition-all active:scale-95 shadow-lg shadow-blue-600/20 group"{(icon("send","w-4 h-4 group-hover:translate-x-1 group-hover:-translate-y-1 transition-transform"))"开始合作"}
        }}
        div class="lg:col-span-2 space-y-10"{
        a href="/skills/research?view=sheets" class="group block rounded-2xl border border-blue-100 bg-blue-50 p-6 focus-visible:outline focus-visible:outline-2 focus-visible:outline-blue-600"{
        p class="text-xs font-semibold tracking-wider text-blue-600 mb-2"{"RESEARCH WORKSPACE"}h3 class="text-xl font-bold text-gray-900"{"Research 研究工作台"}
        p class="mt-2 text-sm leading-relaxed text-gray-600"{"深度研究、资料整理与电子表格。编辑数据和公式，保存后随时继续。"}
        span class="mt-4 flex items-center gap-2 text-sm font-semibold text-blue-700"{"打开研究表格 "(icon("arrow-right","h-4 w-4"))}}
        div class="grid grid-cols-2 sm:grid-cols-4 gap-4"{
        @for (i,(label,symbol,color)) in [("文章","file-text","blue"),("浏览","eye","purple"),("点赞","heart","rose"),("评论","message-circle","amber")].iter().enumerate(){
        div class="bg-white rounded-2xl border border-gray-100 p-5 flex flex-col items-center gap-2 hover:shadow-md hover:-translate-y-0.5 transition-all"{
            div class=(format!("w-10 h-10 rounded-xl flex items-center justify-center bg-{color}-50")){(icon(symbol,&format!("w-5 h-5 text-{color}-500")))}
            span class="text-2xl font-black text-gray-900"{(grouped(stats[i].as_u64().unwrap_or_default()))}
            span class="text-xs text-gray-400 font-semibold uppercase tracking-wider"{(label)}
        }}}
        div class="ms-dither-card"{
            div class="flex items-center justify-between gap-2 mb-3"{
                span class="font-mono text-[10px] font-bold uppercase tracking-[0.28em] text-gray-500"{"BAYER 4×4 · 暖纸点阵签章"}
                span class="font-mono text-[10px] text-gray-400"{"轻扫或点击点阵"}
            }
            canvas data-dither-canvas="" class="ms-dither-canvas" role="img" aria-label="暖纸印刷点阵交互画布"{"BAYER"}
        }
        div{
        div class="flex items-center justify-between mb-5"{h3 class="text-lg font-black text-gray-900"{"最新文章"}a href="/blog" class="flex items-center gap-1 text-sm text-blue-600 font-semibold hover:gap-2 transition-all"{"查看全部 "(icon("arrow-right","w-4 h-4"))}}
        div class="space-y-4"{
        @for p in &posts{
            a href=(format!("/blog/{}",segment(field(p,"slug")))) class="block bg-white rounded-2xl border border-gray-100 p-5 hover:shadow-md hover:-translate-y-0.5 transition-all group"{
            div class="flex items-start justify-between gap-4"{div class="flex-1 min-w-0"{
            h4 class="text-[15px] font-bold text-gray-900 group-hover:text-blue-600 transition-colors leading-snug"{(field(p,"title"))}
            @if !field(p,"excerpt").is_empty(){p class="text-sm text-gray-500 mt-1.5 line-clamp-2 leading-relaxed"{(field(p,"excerpt"))}}
            div class="flex items-center gap-4 mt-3"{
            span class="flex items-center gap-1 text-xs text-gray-400"{(icon("clock","w-3 h-3"))(field(p,"created_at").get(..10).unwrap_or_default().replace('-',"/"))}
            @if !rows(&p["tags"]).is_empty(){div class="flex items-center gap-1.5"{@for tag in rows(&p["tags"]).iter().take(3){span class="px-2 py-0.5 bg-gray-50 text-gray-500 rounded text-[10px] font-semibold"{(tag.as_str().unwrap_or_default())}}}}
            @if p["view_count"].as_i64().unwrap_or_default()>0{span class="flex items-center gap-1 text-xs text-gray-400"{(icon("eye","w-3 h-3"))(p["view_count"])}}
            }}(icon("arrow-right","w-4 h-4 text-gray-300 group-hover:text-blue-500 flex-shrink-0 mt-1 transition-colors"))}}}}
        }}}
        @if !rows(&gallery).is_empty(){
            div class="mt-20"{div class="relative overflow-hidden rounded-3xl border border-gray-100 shadow-sm hover:shadow-xl transition-all duration-500"{
            div class="ms-accordion ms-accordion-gallery"{@for photo in rows(&gallery).iter().take(4){
            @let url=media(field(photo,"url"));
            @let title=field(photo,"title");
            a href="/gallery" class="ms-accordion-item"{
                img src=(url) alt=(title) sizes="(max-width: 768px) 74vw, 35vw" srcset=[crate::pages::cover_set(url)] loading="lazy";
                div class="ms-accordion-caption"{
                    strong{(title)}
                }
            }}}
            div class="ms-accordion-gallery-overlay"{div class="flex items-center gap-2 mb-3"{(icon("camera","w-5 h-5 text-white"))span class="text-[10px] font-black uppercase tracking-[0.3em] text-white/80"{"Gallery"}}
            h2 class="text-3xl md:text-5xl font-black tracking-tighter text-white mb-2"{"视觉存档"}p class="text-sm md:text-base text-white/70 mb-4 max-w-lg"{"极简主义摄影与视觉创作存档 · 共 "(rows(&gallery).len())" 张作品"}
            div class="flex items-center gap-2 text-white font-bold text-sm"{span{"进入画廊"}(icon("arrow-up-right","w-4 h-4"))}}}}}
        }
        div id="contact" class="mt-32 pt-16 border-t border-gray-100" style="scroll-margin-top:100px"{
        div class="max-w-2xl mx-auto"{div class="mb-12 text-center"{p class="text-[10px] font-black uppercase tracking-[0.3em] text-blue-600 mb-3"{"Get In Touch"}h2 class="text-4xl font-black tracking-tighter text-gray-900 mb-4"{"开始一段对话"}p class="text-gray-500 leading-relaxed"{"无论是合作咨询、技术交流，还是只是打个招呼——我都很乐意收到你的消息。"}}
        form id="contact-form" class="space-y-5"{
            div class="grid grid-cols-1 sm:grid-cols-2 gap-5"{
            div class="space-y-2"{label for="contact-name" class="text-[10px] font-black uppercase tracking-widest text-gray-400"{"姓名 " span class="text-blue-500"{"*"}}input id="contact-name" name="name" maxlength="60" required placeholder="你的名字" class="w-full px-4 py-3 rounded-xl border border-gray-200 bg-white text-gray-900 text-sm placeholder:text-gray-300 focus:outline-none focus:border-blue-400 focus:ring-2 focus:ring-blue-50 transition-all";}
            div class="space-y-2"{label for="contact-email" class="text-[10px] font-black uppercase tracking-widest text-gray-400"{"邮箱 " span class="text-blue-500"{"*"}}input id="contact-email" name="email" required type="email" maxlength="254" placeholder="your@email.com" class="w-full px-4 py-3 rounded-xl border border-gray-200 bg-white text-gray-900 text-sm placeholder:text-gray-300 focus:outline-none focus:border-blue-400 focus:ring-2 focus:ring-blue-50 transition-all";}}
            div class="space-y-2"{label for="contact-message" class="text-[10px] font-black uppercase tracking-widest text-gray-400"{"留言 " span class="text-blue-500"{"*"}}textarea id="contact-message" name="message" maxlength="10000" required rows="5" placeholder="告诉我你的想法、合作需求，或者只是打个招呼……" class="w-full px-4 py-3 rounded-xl border border-gray-200 bg-white text-gray-900 text-sm placeholder:text-gray-300 focus:outline-none focus:border-blue-400 focus:ring-2 focus:ring-blue-50 transition-all resize-none"{}}
            button type="submit" class="w-full bg-blue-600 text-white py-4 rounded-2xl font-bold flex items-center justify-center gap-2 hover:bg-blue-700 transition-all active:scale-95 shadow-lg shadow-blue-600/20 disabled:opacity-60 disabled:cursor-not-allowed group"{(icon("send","w-4 h-4 group-hover:translate-x-0.5 group-hover:-translate-y-0.5 transition-transform"))"发送消息"}
            p role="status" class="text-sm font-medium" style="margin-top:0"{}
        }}}
    }
    })?.into_response())
}
fn grouped(value: u64) -> String {
    let digits = value.to_string();
    let mut result = String::new();
    for (index, c) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            result.push(',')
        }
        result.push(c);
    }
    result
}
