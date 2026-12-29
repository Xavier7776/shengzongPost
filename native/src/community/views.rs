use super::*;
use crate::layout::{icon, segment};
use maud::html;
const CARD: &str = "bg-white border border-gray-100 rounded-2xl p-5 mb-3";
pub(super) async fn center(
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    uri: Uri,
) -> Result<Response> {
    let c = auth.config()?;
    let uid = match c.actor(&h).await {
        Ok(a) => a.id,
        Err(Failure(StatusCode::UNAUTHORIZED, _)) => return Ok(login()),
        Err(e) => return Err(e),
    };
    let submissions = history(&c.db, uid).await?;
    let edit = uri.path() == "/dashboard/edit";
    let title = if edit { "选择文章" } else { "编辑中心" };
    let posts: Vec<Value> = if edit {
        authors_posts(&c.db, uid).await?
    } else {
        vec![]
    };
    Ok(layout::page(uri.path(),title,html!{
 div class="min-h-screen bg-[#FAFAF8] pt-24 pb-20 px-4"{div class="max-w-2xl mx-auto"{
 a href=(if edit{"/dashboard"}else{"/"}) class="inline-flex items-center gap-2 text-xs font-black tracking-widest text-gray-400 hover:text-gray-900 transition-colors mb-8"{(icon("arrow-left","w-3.5 h-3.5"))(if edit{"返回编辑中心"}else{"返回首页"})}

 @if edit{
 h1 class="text-2xl font-black tracking-tighter text-gray-900 mb-2"{(title)}
 p class="text-sm text-gray-400 mb-8"{"只显示你发布的文章，选择后提交编辑请求，管理员审核通过后生效"}
 div class="relative mb-6"{(icon("search","absolute left-3.5 top-1/2 -translate-y-1/2 w-4 h-4 text-gray-300"))
 input id="author-search" placeholder="搜索文章标题或 slug…" class="w-full bg-white border border-gray-200 rounded-xl pl-10 pr-4 py-3 text-sm text-gray-700 focus:outline-none focus:border-blue-400 transition-colors";}
 div id="author-empty" hidden[!posts.is_empty()] class="py-16 text-center text-gray-300"{(icon("file-text","w-10 h-10 mx-auto mb-3"))p class="text-sm font-bold"{(if posts.is_empty(){"你还没有发布过文章"}else{"没有匹配的文章"})}}
 div class="space-y-2"{@for p in &posts{
 @let approved=submissions.iter().any(|r|r["status"]=="approved"&&r["post_slug"]==p["slug"]);
 a data-author-post=(format!("{} {}",field(p,"title"),field(p,"slug"))) href=(format!("/dashboard/edit/{}",segment(field(p,"slug")))) class="flex items-center gap-4 bg-white border border-gray-100 rounded-2xl px-5 py-4 hover:border-blue-200 hover:shadow-md transition-all duration-200 group"{
 div class="flex-1 min-w-0"{div class="flex items-center gap-2 mb-0.5 flex-wrap"{p class="font-bold text-gray-900 truncate group-hover:text-blue-600 transition-colors"{(field(p,"title"))}
 @if approved{span class="flex-shrink-0 inline-flex items-center gap-1 text-[10px] font-black text-green-600 bg-green-50 border border-green-200 px-1.5 py-0.5 rounded-md"{(icon("circle-check","w-2.5 h-2.5"))"已通过"}}}
 p class="text-xs text-gray-400 font-mono mt-0.5 truncate"{"/"(field(p,"slug"))}
 @if !rows(&p["tags"]).is_empty(){div class="flex gap-1.5 mt-2 flex-wrap"{@for tag in rows(&p["tags"]).iter().take(4){span class="text-[10px] uppercase tracking-widest font-bold bg-gray-50 text-gray-400 px-2 py-0.5 rounded-md border border-gray-100"{(tag.as_str().unwrap_or_default())}}}}}
 div class="flex-shrink-0 flex items-center gap-2 text-gray-300 group-hover:text-blue-500 transition-colors"{(icon("pen-line","w-4 h-4"))}
 }}}
 }@else{
 div class="flex items-center justify-between mb-8"{
 div{h1 class="text-2xl font-black tracking-tighter text-gray-900"{(title)}p class="text-sm text-gray-400 mt-1"{"提交文章修改，等待管理员审核后生效"}}
 div class="flex items-center gap-2"{a class="flex items-center gap-2 bg-gray-900 hover:bg-gray-700 text-white text-sm font-bold px-4 py-2.5 rounded-xl transition-colors" href="/dashboard/new"{(icon("plus","w-4 h-4"))"新建文章"}
 a class="flex items-center gap-2 bg-blue-600 hover:bg-blue-700 text-white text-sm font-bold px-4 py-2.5 rounded-xl transition-colors" href="/dashboard/edit"{(icon("pen-line","w-4 h-4"))"编辑文章"}}}
 div class="grid grid-cols-3 gap-3 mb-8"{@for (key,label,color) in [("","全部提交","text-gray-900"),("pending","审核中","text-amber-600"),("approved","已通过","text-green-600")]{
 div class="bg-white border border-gray-100 rounded-2xl p-4 text-center"{p class=(format!("text-2xl font-black {color}")){(submissions.iter().filter(|r|key.is_empty()||r["status"]==key).count())}p class="text-xs text-gray-400 mt-0.5"{(label)}}}}
 div class="bg-white border border-gray-100 rounded-2xl overflow-hidden"{
 div class="px-6 py-4 border-b border-gray-50"{h2 class="text-sm font-black text-gray-700"{"提交历史"}}
 @if submissions.is_empty(){div class="py-16 text-center text-gray-300"{(icon("file-text","w-10 h-10 mx-auto mb-3"))p class="text-sm font-bold"{"还没有提交过编辑"}}}
 @for row in &submissions{
 @let status=field(row,"status");
 @let slug=field(row,"post_slug");
 @let (label,style)=match status{"approved"=>("已通过","text-green-600 bg-green-50"),"rejected"=>("已拒绝","text-red-500 bg-red-50"),_=>("审核中","text-amber-600 bg-amber-50")};
 article class=(CARD){
 div class="flex justify-between gap-3"{h3 class="font-bold"{(field(row,"post_title"))}span class=(format!("text-xs px-2 py-1 rounded-lg {style}")){(label)}}
 small class="text-gray-400"{(field(row,"created_at").get(..10).unwrap_or_default())}
 @if !row["admin_note"].is_null(){p class="my-3 text-sm text-gray-600"{(field(row,"admin_note"))}}
 @if status=="rejected"{a class="block text-blue-600 font-bold" href=(format!("/dashboard/{}?from={}",if slug.starts_with("__new__:"){"new".into()}else{format!("edit/{}",segment(slug))},row["id"])){"修改后重新提交"}}
 }
 }
 }
 }}}
 })?.into_response())
}
pub(super) async fn authors_posts(db: &PgPool, id: i32) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar("SELECT jsonb_build_object('slug',slug,'title',title,'tags',tags,'excerpt',excerpt,'created_at',to_char(created_at AT TIME ZONE 'Asia/Shanghai','YYYY/MM/DD'),'view_count',view_count) FROM posts WHERE author_id=$1 AND published ORDER BY created_at DESC").bind(id).fetch_all(db).await?)
}
pub(super) async fn editor(
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    uri: Uri,
    RawQuery(q): RawQuery,
    Param(params): Param<std::collections::HashMap<String, String>>,
) -> Result<Response> {
    let c = auth.config()?;
    let uid = match c.actor(&h).await {
        Ok(a) => a.id,
        Err(Failure(StatusCode::UNAUTHORIZED, _)) => return Ok(login()),
        Err(e) => return Err(e),
    };
    let slug = params.get("slug");
    let from = routes::params(q)["from"]
        .as_str()
        .map(str::parse::<i32>)
        .transpose()
        .map_err(|_| bad())?;
    let mut post = if let Some(s) = slug {
        sqlx::query_scalar(
            "SELECT to_jsonb(p) FROM posts p WHERE slug=$1 AND author_id=$2 AND published",
        )
        .bind(s)
        .bind(uid)
        .fetch_optional(&c.db)
        .await?
        .ok_or_else(missing)?
    } else {
        Value::Null
    };
    let mut key = slug.map(String::as_str).unwrap_or("").to_string();
    if let Some(rid) = from {
        let v = mine(&c.db, uid, rid).await?;
        let target = field(&v, "post_slug");
        if v["status"] != "rejected"
            || slug.map_or(!target.starts_with("__new__:"), |s| s != target)
        {
            return Err(missing());
        }
        key = target.trim_start_matches("__new__:").to_string();
        post = v;
    }
    let title = if slug.is_some() {
        "编辑文章"
    } else {
        "新建文章"
    };
    Ok(layout::page(uri.path(),title,html!{
 form id="submission" data-actor=(uid) data-new=(slug.is_none()) data-from=(from.map(|v|v.to_string()).unwrap_or_default()){
 p id="admin-message" role="alert" hidden{}p role="status" class="fixed top-0 text-red-600 z-50"{}
 (crate::admin::views::post_editor(&post,title,&key,false,slug.is_none(),&[]))
 }
 })?.into_response())
}

const TOPICS: [(&str, &str); 4] = [
    ("agent", "Agent 前沿"),
    ("rag", "RAG 与检索"),
    ("engineering", "软件工程"),
    ("multimodal", "多模态技术"),
];
pub(super) async fn learn(
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    uri: Uri,
    RawQuery(q): RawQuery,
) -> Result<Response> {
    let c = auth.config()?;
    match library::admin(c, &h).await {
        Ok(_) => {}
        Err(Failure(StatusCode::UNAUTHORIZED, _)) => {
            return Ok(Redirect::temporary("/admin/login").into_response());
        }
        Err(e) => return Err(e),
    }
    let p = routes::params(q);
    if !uri.path().ends_with("archive") {
        return admin::publication::audit::page(c).await;
    }
    let title = "精读历史目录";
    let topic = field(&p, "topic");
    let selected = TOPICS.iter().find(|(key, _)| topic == *key).map(|v| v.0);
    let page = field(&p, "page").parse::<u32>().unwrap_or(1).max(1);
    let counts:Vec<(String,i64)>=sqlx::query_as("SELECT l.topic,count(*) FROM learn_editions l JOIN posts p ON p.id=l.post_id WHERE p.published GROUP BY l.topic").fetch_all(&c.db).await?;
    let total = counts.iter().map(|(_, n)| n).sum::<i64>();
    let count = |key: &str| {
        counts
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, n)| *n)
            .unwrap_or_default()
    };
    let size = 24i64;
    let editions:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('title',p.title,'slug',p.slug,'excerpt',p.excerpt,'topic',l.topic,'published',p.published,'date',l.edition_date) FROM posts p JOIN learn_editions l ON p.id=l.post_id WHERE p.published AND ($1::text IS NULL OR l.topic=$1) ORDER BY l.edition_date DESC,p.id DESC LIMIT $2 OFFSET $3")
    .bind(selected).bind(size+1).bind((i64::from(page)-1)*size).fetch_all(&c.db).await?;
    let href = |num: u32| {
        format!(
            "{}?page={num}&topic={}",
            uri.path(),
            selected.unwrap_or_default()
        )
    };
    Ok(layout::page(uri.path(),title,html!{

 main class="mx-auto w-full max-w-[1320px] px-5 pb-24 pt-28 sm:px-8"{
 header class="mb-9 max-w-3xl"{div class="mb-4 inline-flex items-center gap-2 rounded-full bg-blue-50 px-3 py-1.5 text-xs font-semibold text-blue-700"{(icon("book-open","h-4 w-4"))"AI 技术图解深度学习"}h1 class="text-3xl font-black leading-tight tracking-tight text-gray-900 sm:text-5xl"{"每天真正掌握一项技术"}p class="mt-5 text-base leading-8 text-gray-600"{"Agent 前沿、RAG 与检索、AI 原生软件工程和多模态技术。用可追溯的一手资料、架构拆解、实验结果与动手练习，把重要进展变成自己的工程能力。"}}
 section class="mb-5 flex flex-wrap items-center gap-4 rounded-xl border p-4 text-sm"{p{"本机完成记录：" strong id="archive-completed"{"0"}" 期 · 已浏览不等于已完成；记录仅在此浏览器保存，保留最近 100 期。"}
 label{"当前页学习状态" select id="archive-filter" class="ml-2 rounded border px-2 py-1"{@for (key,text) in [("all","全部"),("learning","学习中"),("practice","待练习"),("completed","已完成")]{option value=(key){(text)}}}}}
 nav class="mb-10 grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5"{
 a href=(uri.path()) class=(if selected.is_none(){"rounded-xl border p-4 transition border-blue-500 bg-blue-50 text-blue-800"}else{"rounded-xl border p-4 transition border-gray-200 bg-white text-gray-700 hover:border-blue-200"}){span class="flex items-center gap-2 text-sm font-bold"{(icon("layers","h-4 w-4"))"全部主题"}span class="mt-2 block text-xs"{(total)" 期专刊"}}
 @for (i,(key,label)) in TOPICS.iter().enumerate(){
 a class=(if selected==Some(*key){"rounded-xl border p-4 transition border-blue-500 bg-blue-50 text-blue-800"}else{"rounded-xl border p-4 transition border-gray-200 bg-white text-gray-700 hover:border-blue-200"}) href=(format!("?topic={key}")){
 span class="block text-sm font-bold"{(label)}
 span class="mt-2 block text-xs"{(["Agent · 工具与规划","RAG · 检索与证据","工程 · AI 原生开发","多模态 · 视觉与音频"][i])" · "(count(key))" 期"}}}}
 section{div class="mb-5 flex flex-wrap items-end justify-between gap-2"{h2 class="text-xl font-bold text-gray-900"{"往期专刊"}p class="inline-flex items-center gap-1.5 text-xs text-gray-500"{(icon("clock","h-4 w-4"))"共 "(selected.map(count).unwrap_or(total))" 期"}}
 @if editions.is_empty(){p class="rounded-2xl bg-gray-50 p-8 text-gray-500"{"精读专刊准备中，敬请期待。"}}
 @for item in editions.iter().take(size as usize){
 article data-archive=(field(item,"slug")) class=(CARD){
 div class="text-gray-500 text-xs mb-2"{(field(item,"date"))" · "(TOPICS.iter().find(|v|v.0==field(item,"topic")).map(|v|v.1).unwrap_or("未分类"))
 }
 h2 class="font-bold text-gray-900"{(field(item,"title"))}
 p class="my-3 text-sm text-gray-600"{(field(item,"excerpt"))}
 a class="inline-flex text-sm font-semibold text-blue-700 mt-2" href=(format!("/{}/{}",if item["published"]==true{"blog"}else{"admin/edit"},segment(field(item,"slug")))){(if item["published"]==true{"阅读原文 →"}else{"查看草稿 →"})}
 }}
 @if page>1||editions.len()>size as usize{footer class="flex justify-between py-5"{@if page>1{a href=(href(page-1)){"上一页"}}span{"第 "(page)" 页"}@if editions.len()>size as usize{a href=(href(page.saturating_add(1))){"下一页"}}}}
 }}
 })?.into_response())
}
