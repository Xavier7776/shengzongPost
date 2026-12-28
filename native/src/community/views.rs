use super::*;
use crate::layout::{icon, segment};
use maud::html;
const CARD: &str = "bg-white border border-gray-100 rounded-2xl p-5 mb-3";
const BLUE: &str = "inline-flex items-center gap-2 bg-blue-600 hover:bg-blue-700 text-white text-sm font-bold px-4 py-2.5 rounded-xl transition-colors";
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
 a href=(if edit{"/dashboard"}else{"/"}) class="inline-flex items-center gap-2 text-xs font-black tracking-widest text-gray-400 hover:text-gray-900 mb-8"{(icon("arrow-left","w-4 h-4"))(if edit{"返回编辑中心"}else{"返回首页"})}
 div class="flex items-center justify-between mb-8 gap-4 flex-wrap"{
 div{h1 class="text-2xl font-black tracking-tighter text-gray-900"{(title)}
 p class="text-sm text-gray-400 mt-1"{(if edit{"选择你已发表的文章进行修改"}else{"提交文章修改，等待管理员审核后生效"})}}
 div class="flex items-center gap-2"{a class="flex items-center gap-2 bg-gray-900 hover:bg-gray-700 text-white text-sm font-bold px-4 py-2.5 rounded-xl" href="/dashboard/new"{(icon("plus","w-4 h-4"))"新建文章"}
 @if !edit{a class=(BLUE) href="/dashboard/edit"{(icon("pencil","w-4 h-4"))"编辑文章"}}}
 }
 @if edit{
 @if posts.is_empty(){p class=(CARD){"暂无已发表的文章"}}
 @for p in &posts{
 @let pending=submissions.iter().any(|r|r["status"]=="pending"&&r["post_slug"]==p["slug"]);
 div class=(CARD){h2 class="font-bold"{(field(p,"title"))}p class="text-sm text-gray-500 my-3"{(field(p,"excerpt"))}
 @if pending{span class="text-amber-600"{"审核中"}}@else{a class="text-blue-600 font-bold" href=(format!("/dashboard/edit/{}",segment(field(p,"slug")))){"编辑文章 →"}}}
 }
 }@else{
 h2 class="text-sm font-black text-gray-700 mb-4"{"提交历史"}
 @if submissions.is_empty(){div class=(CARD){"暂无提交记录"}}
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
 }}
 })?.into_response())
}
pub(super) async fn authors_posts(db: &PgPool, id: i32) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar("SELECT jsonb_build_object('slug',slug,'title',title,'excerpt',excerpt,'created_at',created_at,'view_count',view_count) FROM posts WHERE author_id=$1 AND published ORDER BY created_at DESC").bind(id).fetch_all(db).await?)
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
 div class="min-h-screen bg-[#FAFAF8] pt-24 pb-20 px-4"{
 form id="submission" class="max-w-4xl mx-auto space-y-4" data-actor=(uid) data-new=(slug.is_none()) data-from=(from.map(|v|v.to_string()).unwrap_or_default()){
 div class="flex items-center gap-4"{a href="/dashboard"{(icon("arrow-left","w-5 h-5"))}h1 class="font-black text-xl flex-1"{(title)}button class=(BLUE) type="submit"{"提交审核"}}
 p class="text-red-600" role="alert"{}
 input required name="title" class="w-full p-4 rounded-xl text-xl font-bold border" placeholder="文章标题" maxlength="300" value=(field(&post,"title"));
 div class="grid sm:grid-cols-2 gap-3"{
 input required name="slug" class="p-3 rounded-xl border" placeholder="文章 Slug" maxlength="160" value=(key) readonly[slug.is_some()];
 input name="tags" class="p-3 rounded-xl border" placeholder="标签，用逗号分隔" value=(rows(&post["tags"]).iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "));
 input name="excerpt" class="p-3 rounded-xl border" placeholder="摘要" value=(field(&post,"excerpt"));
 input name="cover_image" class="p-3 rounded-xl border" placeholder="封面图片地址" value=(field(&post,"cover_image"));
 }
 (crate::admin::media::control("submission-cover","上传封面"))(crate::admin::media::control("submission","插入图片"))
 textarea required name="content" class="w-full p-6 border rounded-xl leading-8" rows="18" placeholder="文章正文"{(field(&post,"content"))}
 }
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
    let archive = uri.path().ends_with("archive");
    let title = if archive {
        "精读历史目录"
    } else {
        "出版状态与内容一致性"
    };
    let topic = field(&p, "topic");
    let selected = TOPICS.iter().find(|(key, _)| topic == *key).map(|v| v.0);
    let page = field(&p, "page").parse::<u32>().unwrap_or(1).max(1);
    let size = if archive { 24i64 } else { 60 };
    let editions:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('title',p.title,'slug',p.slug,'excerpt',p.excerpt,'topic',l.topic,'published',p.published,'date',l.edition_date,'status',l.status,
 'structure',l.document IS NOT NULL,'aligned',(l.document->>'title'=p.title AND l.document->>'date'=l.edition_date::text AND l.document->>'topic'=l.topic AND l.document->>'excerpt'=p.excerpt))
 FROM posts p LEFT JOIN learn_editions l ON p.id=l.post_id
 WHERE (CASE WHEN $1::bool THEN p.published AND l.post_id IS NOT NULL ELSE l.post_id IS NOT NULL OR p.slug LIKE 'daily-learn-%' END)
 AND ($2::text IS NULL OR l.topic=$2) ORDER BY l.edition_date DESC NULLS LAST,p.id DESC LIMIT $3 OFFSET $4")
 .bind(archive).bind(selected).bind(size+1).bind((i64::from(page)-1)*size).fetch_all(&c.db).await?;
    let dates: Vec<String> = if archive {
        vec![]
    } else {
        sqlx::query_scalar("SELECT DISTINCT l.edition_date::text FROM learn_editions l JOIN posts p ON p.id=l.post_id WHERE p.published AND l.edition_date>=current_date-31").fetch_all(&c.db).await?
    };
    let today = (chrono::Utc::now() + chrono::Duration::hours(8)).date_naive();
    let href = |num: u32| {
        format!(
            "{}?page={num}&topic={}",
            uri.path(),
            selected.unwrap_or_default()
        )
    };
    Ok(layout::page(uri.path(),title,html!{
 main class="min-h-screen bg-[#FAFAF8] px-4 py-10"{
 div class="max-w-5xl mx-auto"{
 a class="text-sm text-gray-500 inline-flex items-center gap-2 mb-7" href=(if archive{"/admin/learn"}else{"/admin"}){(icon("arrow-left","w-4 h-4"))(if archive{"返回发布检查"}else{"返回管理后台"})}
 div class="flex flex-wrap gap-4 items-center justify-between mb-8"{h1 class="text-3xl font-black tracking-tight text-gray-900"{(title)}@if !archive{a class=(BLUE) href="/admin/learn/archive"{"精读历史目录"}}}
 @if !archive{
 section class=(CARD){h2 class="font-bold mb-3"{"最近 7 / 30 天出版日历"}
 div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(42px,1fr));gap:5px"{
 @for offset in (0..30).rev(){
 @let day=today-chrono::Duration::days(offset);@let published=dates.contains(&day.to_string());
 span title=(day) style=(if published{"background:#d1fae5;color:#047857"}else{"background:#f1f5f9;color:#64748b"}) class="rounded-lg text-center text-xs py-2"{(day.format("%m/%d"))}
 }}
 p class="text-sm text-gray-500 mt-3"{"绿色表示当日有已发布文章。此处仅对照日期、主题、标题与摘要，完整发布审核仍在原站。"}
 }}
 nav class="flex flex-wrap gap-3 mb-6"{a href=(uri.path()) class="py-2 font-bold text-sm"{"全部"}@for(k,name)in TOPICS{a href=(format!("?topic={k}")) class=(if selected==Some(k){BLUE}else{"px-4 py-2 text-gray-600 font-bold text-sm bg-white rounded-xl border"}){(name)}}}
 @if editions.is_empty(){p class=(CARD){"暂无精读记录"}}
 @for item in editions.iter().take(size as usize){
 article class=(CARD){
 div class="text-gray-500 text-xs mb-2"{(field(item,"date"))" · "(TOPICS.iter().find(|v|v.0==field(item,"topic")).map(|v|v.1).unwrap_or("未分类"))
 @if !archive{" · "(if item["structure"]!=true{"缺少原始结构"}else if item["aligned"]!=true{"字段不一致"}else if item["published"]!=true{"草稿"}else{"已发布"})}}
 h2 class="font-bold text-gray-900"{(field(item,"title"))}
 @if archive{p class="my-3 text-sm text-gray-600"{(field(item,"excerpt"))}}
 a class="inline-flex text-sm font-semibold text-blue-700 mt-2" href=(format!("/{}/{}",if item["published"]==true{"blog"}else{"admin/edit"},segment(field(item,"slug")))){(if item["published"]==true{"阅读原文 →"}else{"查看草稿 →"})}
 }}
 footer class="flex justify-between py-5"{@if page>1{a href=(href(page-1)){"上一页"}}span{"第 "(page)" 页"}@if editions.len()>size as usize{a href=(href(page.saturating_add(1))){"下一页"}}}
 }}
 })?.into_response())
}
