use super::*;
use crate::layout::{icon, segment};
use axum::extract::RawQuery;
use maud::{Markup, html};

pub(crate) const BUTTON: &str = "px-3 py-2 text-xs font-bold rounded-xl bg-gray-100 hover:bg-blue-50 hover:text-blue-600 transition-colors";
pub(super) const PRIMARY: &str = "px-4 py-2 text-xs font-bold rounded-xl bg-blue-600 text-white hover:bg-blue-700 transition-colors";
const STYLE: &str = "#management [hidden]{display:none!important}#management button:disabled:not([class*='disabled:opacity-']){opacity:.5}#management [aria-pressed=true]:not([data-queue]){background:#2563eb;color:white}#management input:not([type=checkbox],[type=file],.image-filter,#pet-import input,#admin-editor input),#management textarea,#management select:not(.image-filter,#pet-import select){padding:10px 12px;border:1px solid #e5e7eb;border-radius:10px;background:white;width:100%}#management label:not(.catalog-upload,.first-upload,[data-slug] label,#admin-editor label,#pet-import label){font-size:13px;color:#4b5563}#management .admin-bar{display:flex;align-items:center;gap:8px;flex-wrap:wrap}#management .admin-row{display:flex;align-items:center;flex-wrap:wrap;gap:12px;padding:18px 24px;background:white;border:1px solid #e5e7eb;border-radius:16px;margin-bottom:12px}#management .admin-row:hover{border-color:#bfdbfe}#admin-message{position:fixed;z-index:60;top:12px;left:50%;transform:translateX(-50%);border-radius:8px;color:#991b1b;background:#fee2e2;padding:10px 16px}@media(max-width:800px){#management>div>header{flex-wrap:wrap;gap:12px;padding:18px}#management .admin-row{padding:14px}}";
pub(super) fn page(uri: &Uri, title: &str, content: Markup) -> Result<Response> {
    Ok(layout::page(uri.path(),title,html!{style{(STYLE)}div id="management" class="min-h-screen bg-[#FAFAF8]"{p id="admin-message" role="alert" hidden{}(content)}})?.into_response())
}
pub(super) async fn dashboard(
    Extension(auth): Extension<Auth>,
    uri: Uri,
    h: HeaderMap,
    RawQuery(raw): RawQuery,
) -> Result<Response> {
    let Some(db) = page_db(&auth, &h).await? else {
        return Ok(login());
    };
    let posts:Vec<Value>=sqlx::query_scalar("SELECT to_jsonb(a) FROM (SELECT p.id,p.slug,p.title,p.excerpt,p.tags,p.published,p.created_at,p.updated_at,p.author_id,u.name AS author_name,u.avatar AS author_avatar FROM posts p LEFT JOIN users u ON p.author_id=u.id ORDER BY p.created_at DESC) a").fetch_all(&db).await?;
    let (comments,edits):(i64,i64)=sqlx::query_as("SELECT (SELECT count(*) FROM comments WHERE status='pending'),(SELECT count(*) FROM post_edit_requests WHERE status='pending')").fetch_one(&db).await?;
    let params = routes::params(raw);
    let status = field(&params, "status");
    let tag = field(&params, "tag");
    let filtered = run(
        "admin.filter",
        &json!({"posts":posts,"status":status,"tag":tag}),
    )?;
    let indices = rows(&filtered["indices"]);
    let link = |s: &str, t: &str| format!("/admin?status={}&tag={}", segment(s), segment(t));
    let list = html! {

    main class="max-w-4xl mx-auto px-8 py-10"{
    div class="flex flex-wrap items-center gap-2 mb-6"{
    div class="flex items-center gap-1 bg-gray-100 rounded-xl p-1 mr-2"{
    @for (key,label,symbol) in [("","全部",""),("published","已发布","eye"),("draft","草稿","eye-off")]{
        a class=(if status==key{"flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-black transition-all bg-white text-gray-900 shadow-sm"}else{"flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-black transition-all text-gray-500 hover:text-gray-700"}) aria-current=[(status==key).then_some("true")] href=(link(key,tag)){
        @if !symbol.is_empty(){(icon(symbol,"w-3 h-3"))}(label)}
    }}
    @if !rows(&filtered["tags"]).is_empty(){span class="w-px h-5 bg-gray-200"{}}
    @for v in rows(&filtered["tags"]){@let name=v.as_str().unwrap_or_default();
        a class="flex items-center gap-1 px-3 py-1.5 rounded-xl text-[11px] font-black uppercase tracking-wide transition-all bg-gray-100 text-gray-500 hover:bg-gray-200" aria-current=[(tag==name).then_some("true")] href=(link(status,if tag==name{""}else{name})){(name)}}
    span class="ml-auto text-xs text-gray-400 font-mono"{(indices.len())" / "(posts.len())" 篇"}
    button class="flex items-center gap-1 px-2 py-1 rounded-lg text-xs font-bold text-gray-400 hover:text-blue-600 transition-colors" data-operation="select" title="全选" aria-label="全选"{(icon("square","w-4 h-4"))}
    }
    @if indices.is_empty(){p class="text-center py-24 text-gray-400"{"没有符合条件的文章"}}
    div class="space-y-3"{
    @for idx in indices{
    @let p=&posts[idx.as_u64().unwrap()as usize];
    @let slug=field(p,"slug");
    @let live=p["published"]==true;
    @let author=field(p,"author_name");
    article class="bg-white border rounded-2xl px-6 py-5 flex items-center justify-between gap-4 transition-colors border-gray-100 hover:border-gray-200" data-slug=(slug){
    label class="flex-shrink-0 text-gray-300 hover:text-blue-600 transition-colors" style="cursor:pointer;color:#d1d5db"{
        input type="checkbox" class="sr-only" aria-label=(format!("选择 {}",field(p,"title")));
        (icon("square","w-5 h-5"))(icon("square-check","w-5 h-5 text-blue-600"))
    }
    div class="flex-1 min-w-0"{div class="flex items-center gap-3 mb-1.5 flex-wrap"{
        span class=(if live{"inline-flex items-center gap-1 text-[10px] font-black uppercase tracking-widest px-2 py-0.5 rounded-md bg-green-50 text-green-600"}else{"inline-flex items-center gap-1 text-[10px] font-black uppercase tracking-widest px-2 py-0.5 rounded-md bg-gray-100 text-gray-400"}){(icon(if live{"eye"}else{"eye-off"},"w-3 h-3"))(if live{"已发布"}else{"草稿"})}
        time class="text-xs text-gray-400 font-mono"{(field(p,"created_at").get(..10).unwrap_or_default())}
        @for t in rows(&p["tags"]){@let topic=t.as_str().unwrap_or_default();a class="text-[10px] font-black uppercase tracking-wide px-2 py-0.5 rounded-md transition-colors bg-gray-100 text-gray-400 hover:bg-blue-50 hover:text-blue-500" href=(link(status,if topic==tag{""}else{topic})){(topic)}}}
        h2 class="font-bold text-gray-900 truncate mb-1.5"{a href=(format!("/admin/edit/{}",segment(slug))){(field(p,"title"))}}
        p class="text-xs text-gray-400 font-mono truncate mb-2"{"/"(slug)}
        @if !author.is_empty(){
        div class="flex items-center gap-2 mt-1"{
            div class="w-5 h-5 rounded-full overflow-hidden bg-blue-100 flex-shrink-0 flex items-center justify-center ring-1 ring-white"{@if let Some(url)=p["author_avatar"].as_str().map(layout::media).filter(|s|!s.is_empty()){img class="w-full h-full object-cover" src=(url) alt="";}@else{span class="text-blue-600 text-[9px] font-black"{(author.chars().next().unwrap_or('?').to_uppercase().to_string())}}}
            a class="text-xs font-bold text-gray-500 hover:text-blue-600 transition-colors" href=(format!("/profile/{}",p["author_id"])){(author)}}}}
    div class="flex items-center gap-2 flex-shrink-0"{
        a class="p-2 text-gray-400 hover:text-blue-600 hover:bg-blue-50 rounded-lg transition-colors" href=(format!("/admin/edit/{}",segment(slug))) title="编辑" aria-label="编辑"{(icon("pencil","w-4 h-4"))}
        button class=(if live{"p-2 text-gray-400 hover:text-green-600 hover:bg-green-50 rounded-lg transition-colors disabled:opacity-40"}else{"p-2 text-gray-400 hover:text-green-600 hover:bg-green-50 rounded-lg transition-colors disabled:opacity-40"}) data-operation=(if live{"unpublish"}else{"publish"}) title=(if live{"取消发布"}else{"发布"}){(icon(if live{"eye-off"}else{"eye"},"w-4 h-4"))}
        button class="p-2 text-gray-400 hover:text-red-600 hover:bg-red-50 rounded-lg transition-colors disabled:opacity-40" data-operation="delete" title="删除" aria-label="删除"{(icon("trash-2","w-4 h-4"))}
    }}}
    }
    div id="batch" hidden class="fixed bottom-0 left-0 right-0 bg-white border-t px-8 py-4 flex items-center justify-center gap-3"{
    span id="selection"{}@for(k,v)in[("publish","批量发布"),("unpublish","批量取消发布"),("delete","批量删除"),("clear","取消选择")]{button class=(BUTTON) data-operation=(k){(v)}}
    }
    }
    };
    let dashboard = layout::view(
        "ui.admin",
        json!({"count":posts.len(),"comments":comments,"edits":edits}),
        |s| {
            let name = match s {
                "posts" => return list.clone(),
                "reviews" => "clipboard-check",
                "comments" => "message-circle",
                "shop" => "shopping-bag",
                "projects" => "folder-kanban",
                "learn" => "book-open",
                "study" => "notebook-pen",
                "charts" => "chart-column",
                "new" => "plus",
                _ => s,
            };
            icon(name, "w-4 h-4")
        },
    )?;
    page(&uri, "管理后台 · MindStack", dashboard)
}
pub(super) async fn editor(
    Extension(auth): Extension<Auth>,
    uri: Uri,
    h: HeaderMap,
    Param(params): Param<std::collections::HashMap<String, String>>,
) -> Result<Response> {
    let Some(db) = page_db(&auth, &h).await? else {
        return Ok(login());
    };
    let p = if let Some(slug) = params.get("slug") {
        get_post(&db, slug).await?
    } else {
        Value::Null
    };
    let authors = lists(&db, "users").await?;
    let title = if p.is_null() {
        "新建文章"
    } else {
        "编辑文章"
    };
    page(
        &uri,
        title,
        post_editor(&p, title, field(&p, "slug"), true, p.is_null(), &authors),
    )
}
pub(super) async fn queue(
    Extension(auth): Extension<Auth>,
    uri: Uri,
    h: HeaderMap,
) -> Result<Response> {
    let Some(db) = page_db(&auth, &h).await? else {
        return Ok(login());
    };
    let comments = uri.path().ends_with("comments");
    let items = lists(&db, if comments { "comments" } else { "reviews" }).await?;
    let title = if comments {
        "评论审核"
    } else {
        "编辑审核"
    };
    let pending = items.iter().filter(|i| i["status"] == "pending").count();
    let summary = if comments {
        format!("{} 条评论", items.len())
    } else {
        format!("{} 条请求 · {pending} 条待审核", items.len())
    };
    page(
        &uri,
        title,
        html! {
            (admin_header(title,&summary,html!{}))
            main class=(if comments{"max-w-3xl mx-auto px-8 py-10"}else{"max-w-3xl mx-auto px-8 py-8 space-y-4"}){
            div class=(if comments{"flex gap-2 mb-8"}else{"flex gap-1 bg-white border border-gray-100 rounded-xl p-1 w-fit"}){
            @for (k,v) in [("pending","待审核"),("approved","已通过"),("rejected","已拒绝"),("all","全部")]{
            @if !comments||k!="all"{
            button class=(if comments{"comment-filter px-4 py-2 rounded-xl text-sm font-bold transition-colors relative"}else{"review-filter px-4 py-1.5 rounded-lg text-xs font-black transition-colors"}) data-queue=(k) aria-pressed=(k=="pending"){
            (v)@if k=="pending"{@if !comments{" "(pending)}@else if pending>0{span class="ml-2 text-[10px] font-black px-1.5 py-0.5 rounded-full"{(pending)}}}
            }}}}
            div id="queue-empty" hidden[pending!=0] class="text-center py-24 text-gray-300"{
                (icon(if comments{"message-circle"}else{"clock"},"w-10 h-10 mx-auto mb-3"))
                p class="font-bold text-sm"{(if comments{"暂无待审核评论"}else{"暂无待审核请求"})}}
            div class="space-y-3"{
            @for i in &items{
            article class="bg-white border border-gray-100 rounded-2xl px-6 py-5 hover:border-gray-200 transition-colors" data-status=(field(i,"status")) hidden[i["status"]!="pending"] data-endpoint=(format!("/api/{}/{}",if comments{"comments"}else{"edit-requests/all"},i["id"])){
            div class="flex items-start justify-between gap-4"{
            div class="flex-1 min-w-0"{
            div class="flex items-center gap-3 mb-2 flex-wrap"{
            span class="text-sm font-black text-gray-900"{(field(i,"user_name"))}
            @if i["user_role"]=="admin"{span class="text-blue-600"{(icon("shield","w-3 h-3"))"管理员"}}
            a class="text-[10px] font-black uppercase tracking-widest text-blue-500 bg-blue-50 px-2 py-0.5 rounded-md hover:bg-blue-100 transition-colors" href=(format!("/blog/{}",segment(field(i,"post_slug")))){(field(i,"post_slug"))}
            time class="text-xs text-gray-400 font-mono"{(field(i,"created_at").get(..16).unwrap_or_default().replace('T'," "))}}
            @if !comments{h2 class="font-bold"{(field(i,"title"))}}
            p class="text-sm text-gray-600 leading-relaxed whitespace-pre-wrap"{(field(i,"content"))}
            @if !comments&&i["status"]=="pending"{textarea placeholder="审核备注" rows="2"{}}
            }
            div class="flex gap-2 flex-shrink-0 mt-0.5"{
            @if i["status"]=="pending"{
            button class="flex items-center gap-1 bg-green-500 hover:bg-green-600 text-white text-xs font-bold px-3 py-2 rounded-xl transition-colors disabled:opacity-50" data-operation="approve"{(icon("check","w-3 h-3"))"通过"}
            button class="flex items-center gap-1 bg-gray-100 hover:bg-red-100 text-gray-500 hover:text-red-500 text-xs font-bold px-3 py-2 rounded-xl transition-colors disabled:opacity-50" data-operation="reject"{(icon("x","w-3 h-3"))"拒绝"}}
            @if comments{button title="删除" class="flex items-center gap-1 bg-gray-100 hover:bg-red-100 text-gray-400 hover:text-red-500 text-xs font-bold px-3 py-2 rounded-xl transition-colors disabled:opacity-50" data-operation="remove"{(icon("trash-2","w-3 h-3"))}}
            }}}}}}
        },
    )
}

pub(super) fn admin_header(title: &str, summary: &str, actions: Markup) -> Markup {
    html! {header class="bg-white border-b border-gray-100 px-8 py-5 flex items-center justify-between"{
    div class="flex items-center gap-4"{a href="/admin" aria-label="返回后台" class="text-gray-400 hover:text-gray-700 transition-colors"{(icon("arrow-left","w-5 h-5"))}
    div{h1 class="text-xl font-black tracking-tighter text-gray-900"{"ARC" span class="text-blue-600"{"."}" "(title)}p class="text-xs text-gray-400 mt-0.5"{(summary)}}}
    (actions)}}
}

pub(crate) fn post_editor(
    p: &Value,
    title: &str,
    key: &str,
    admin: bool,
    new: bool,
    authors: &[Value],
) -> Markup {
    let cover = layout::media(field(p, "cover_image"));
    let toolbar = [
        ("undo", "undo", "撤销"),
        ("redo", "redo", "重做"),
        ("h2", "heading-2", "二级标题"),
        ("h3", "heading-3", "三级标题"),
        ("bold", "bold", "加粗"),
        ("italic", "italic", "斜体"),
        ("inline", "code", "行内代码"),
        ("insertUnorderedList", "list", "无序列表"),
        ("insertOrderedList", "list-ordered", "有序列表"),
        ("blockquote", "quote", "引用"),
        ("pre", "code-xml", "代码块"),
        ("createLink", "link", "链接"),
        ("insertHorizontalRule", "minus", "分隔线"),
        ("table", "table", "表格"),
        ("image", "image-plus", "图片链接"),
        ("video", "youtube", "嵌入视频"),
    ];
    html! {
    div id="admin-editor" data-original=(key) data-expected=(field(p,"updated_at")) class=(if admin{"h-screen bg-[#FAFAF8] flex flex-col overflow-hidden"}else{"min-h-screen bg-[#FAFAF8] flex flex-col"}){
    header class=(if admin{"bg-white border-b border-gray-100 px-4 py-3 flex items-center gap-2 min-w-0 overflow-x-auto"}else{"bg-white border-b border-gray-100 px-6 py-4 flex items-center gap-3"}){
    a href=(if admin{"/admin"}else{"/dashboard"}) class=(if admin{"p-2 text-gray-400 hover:text-gray-700 rounded-lg hover:bg-gray-100 transition-colors flex-shrink-0"}else{"p-2 text-gray-400 hover:text-gray-700 rounded-lg hover:bg-gray-100 transition-colors flex-shrink-0"}) aria-label="返回"{(icon("arrow-left","w-4 h-4"))}
    h1 class=(if admin{"text-sm font-black text-gray-600 tracking-widest uppercase flex-1 min-w-0 truncate"}else{"text-sm font-black text-gray-600 tracking-widest uppercase flex-1 min-w-0"}){(title)@if !admin{span class="ml-2 text-[10px] font-bold text-amber-500 bg-amber-50 border border-amber-200 px-2 py-0.5 rounded-md normal-case tracking-normal"{"提交后需管理员审核"}}}
    label data-media="" class=(if admin{"flex-shrink-0 flex items-center gap-1.5 text-xs font-bold text-gray-500 hover:text-emerald-600 px-3 py-2 rounded-lg hover:bg-emerald-50 transition-colors disabled:opacity-50"}else{"flex items-center gap-2 text-xs font-bold text-gray-500 hover:text-emerald-600 px-3 py-2 rounded-lg hover:bg-emerald-50 transition-colors disabled:opacity-50"}) style="cursor:pointer"{(icon("image-plus","w-4 h-4"))"插图" input type="file" data-asset=(if admin{"article"}else{"submission"}) accept="image/jpeg,image/png,image/webp,image/gif" hidden;small role="status"{}}
    @if admin{button type="button" data-open-options="" class="flex-shrink-0 flex items-center gap-1.5 text-xs font-bold px-3 py-2 rounded-lg transition-colors text-gray-500 hover:text-orange-600 hover:bg-orange-50"{(icon("paperclip","w-4 h-4"))"附件"}}
    button type="button" class=(if admin{"flex-shrink-0 flex items-center gap-1.5 text-xs font-bold px-3 py-2 rounded-lg transition-colors text-gray-500 hover:text-gray-900 hover:bg-gray-100"}else{"flex items-center gap-2 text-xs font-bold px-3 py-2 rounded-lg transition-colors text-gray-500 hover:text-gray-900 hover:bg-gray-100"}) data-operation="preview"{(icon("eye","w-4 h-4"))"分屏预览"}
    @if admin{button type="button" data-operation="draft" class="flex-shrink-0 flex items-center gap-1.5 text-xs font-bold text-gray-600 border border-gray-200 px-4 py-2 rounded-xl hover:border-gray-400 transition-colors disabled:opacity-50"{(icon("save","w-4 h-4"))"存草稿"}button type="button" data-operation="save" class="flex-shrink-0 flex items-center gap-1.5 text-xs font-bold bg-blue-600 hover:bg-blue-700 text-white px-4 py-2 rounded-xl transition-colors disabled:opacity-50"{"发布"}}
    @else{button type="submit" class="flex items-center gap-2 text-xs font-bold bg-blue-600 hover:bg-blue-700 text-white px-4 py-2 rounded-xl transition-colors disabled:opacity-50"{(icon("send","w-4 h-4"))"提交审核"}}
    }
    div class="flex-shrink-0 border-b border-gray-100 bg-white px-6 py-4 grid grid-cols-1 md:grid-cols-3 gap-4"{
    div{label for="article-title" class="text-[10px] font-black uppercase tracking-widest text-gray-400 block mb-1.5"{"标题"}input class="w-full text-sm text-gray-600 bg-gray-50 border border-gray-200 rounded-xl px-3 py-2 focus:outline-none focus:border-blue-400 focus:bg-white transition font-bold text-gray-900" name="title" id="article-title" maxlength="300" placeholder="文章标题" value=(field(p,"title")) required[!admin];}
    div{label for="article-slug" class="text-[10px] font-black uppercase tracking-widest text-gray-400 block mb-1.5"{"Slug（URL）"@if !admin&&!new{span class="ml-1 text-gray-300 normal-case tracking-normal font-normal"{"编辑时不可修改"}}}
    div class="flex gap-1.5"{input id="article-slug" class=(format!("flex-1 min-w-0 text-sm font-mono text-gray-600 bg-gray-50 border border-gray-200 rounded-xl px-3 py-2 focus:outline-none focus:border-blue-400 focus:bg-white transition {}",if !admin&&!new{"opacity-50 cursor-not-allowed"}else{""})) name="slug" maxlength="160" placeholder="url-friendly-slug" readonly[!admin&&!new] required[!admin] value=(key);
    @if !admin&&new{button type="button" id="slug-generate" class="flex-shrink-0 text-[10px] font-bold text-gray-400 hover:text-blue-600 border border-gray-200 hover:border-blue-300 bg-gray-50 hover:bg-blue-50 px-2.5 py-2 rounded-xl transition-colors disabled:opacity-40 whitespace-nowrap"{"自动生成"}}}}
    div{label for="tags" class="text-[10px] font-black uppercase tracking-widest text-gray-400 block mb-1.5"{"标签（逗号分隔）"}input id="tags" name="tags" class="w-full text-sm text-gray-600 bg-gray-50 border border-gray-200 rounded-xl px-3 py-2 focus:outline-none focus:border-blue-400 focus:bg-white transition" placeholder="Next.js, TypeScript, AI" value=(rows(&p["tags"]).iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "));}
    div class="md:col-span-2"{label for="excerpt" class="text-[10px] font-black uppercase tracking-widest text-gray-400 block mb-1.5"{"摘要"}input id="excerpt" name="excerpt" class="w-full text-sm text-gray-600 bg-gray-50 border border-gray-200 rounded-xl px-3 py-2 focus:outline-none focus:border-blue-400 focus:bg-white transition" placeholder="文章摘要，显示在列表页" value=(field(p,"excerpt"));}
    div{label for="editor-cover" class="text-[10px] font-black uppercase tracking-widest text-gray-400 block mb-1.5"{"封面图"}
    div class="flex gap-2 items-start"{button type="button" data-open-options="" class="flex-shrink-0 w-16 h-10 rounded-lg border-2 border-dashed border-gray-200 bg-gray-50 flex items-center justify-center" title="封面地址与编辑选项" aria-label="封面地址与编辑选项"{
    @if cover.is_empty(){(icon("image-plus","w-4 h-4 text-gray-300"))}@else{img class="w-full h-full object-cover" alt="" src=(cover);}}
    div data-media="" class="flex-1 min-w-0 space-y-1"{label for="editor-cover" style="cursor:pointer" class="w-full flex items-center justify-center gap-1.5 text-xs font-bold text-gray-500 hover:text-blue-600 border border-gray-200 hover:border-blue-300 bg-gray-50 hover:bg-blue-50 px-2 py-1.5 rounded-lg transition-colors disabled:opacity-50"{(icon("image-plus","w-3 h-3"))"上传封面"}
    input type="file" id="editor-cover" data-asset=(if admin{"cover"}else{"submission-cover"}) accept="image/jpeg,image/png,image/webp,image/gif" hidden;small role="status"{}}
    }}}
    dialog id="editor-options" class="m-auto p-6 rounded-2xl w-full max-w-lg space-y-4"{
    div class="flex justify-between items-center"{h2 class="text-lg font-bold"{"编辑选项"}button type="button" data-close-options="" aria-label="关闭"{(icon("x","w-5 h-5"))}}
    label class="block text-sm"{"封面图片地址" input class="block w-full border p-2 rounded-xl" name="cover_image" id="cover" value=(cover);}
    div class="flex gap-3 flex-wrap"{@for (cmd,l) in [("rich","富文本"),("source","源码")]{button type="button" class=(BUTTON) data-operation=(cmd){(l)}}
    @if admin&&key.starts_with("daily-learn-"){button type="button" class=(BUTTON) data-operation="edition"{"修订精读"}}}
    div class="flex flex-wrap gap-2"{@for (cmd,l) in [("p","正文"),("underline","下划线"),("strikeThrough","删除线"),("unlink","取消链接"),("row","增加行"),("column","增加列"),("removeFormat","清除格式")]{button type="button" data-rich=(cmd) class=(BUTTON){(l)}}}
    @if admin{
    label class="block"{"作者" select id="author"{option value=""{"默认作者"}@for a in authors{option value=(a["id"]) selected[p["author_id"]==a["id"]]{(field(a,"name"))}}}}
    (media::control("markdown","添加 Markdown 附件"))
    div id="attachments"{@for att in rows(&p["attachments"]){p class="flex items-center justify-between gap-2 text-sm" data-attachment=(att){(field(att,"filename")) button class="text-red-600" type="button" data-remove-attachment=""{"移除"}}}}
    }}
    dialog id="edition-modal" class="rounded-xl p-6 m-auto w-full max-w-3xl"{
           h2{"修订精读"}label{"修订说明" input id="correction" minlength="10" maxlength="1000";}label{"结构化正文" textarea id="edition-json" rows="16" spellcheck="false"{}}
           p id="edition-error" role="alert"{}div.admin-bar{button class=(BUTTON) data-operation="edition-close"{"取消"}button class=(PRIMARY) data-operation="edition-save"{"确认修订"}}}

    div class="flex-1 flex overflow-hidden"{
    div class="flex-1 flex flex-col overflow-hidden"{
    div id="rich-mode" hidden class="flex flex-col flex-1 overflow-hidden"{
    div role="toolbar" aria-label="富文本工具" class="relative bg-white border-b border-gray-100 px-6 py-2 flex items-center gap-0.5 flex-wrap"{
    @for (i,(key,symbol,label)) in toolbar.iter().enumerate(){
    @if matches!(i,2|4|7|11|13){div class="w-px h-5 bg-gray-200 mx-1.5"{}}
    button type="button" data-rich=(key) title=(label) aria-label=(label) disabled[i<2] class=(if i<2{"p-1.5 rounded-lg transition-colors text-gray-500 hover:text-gray-900 hover:bg-gray-100 disabled:opacity-30"}else{"p-1.5 rounded-lg transition-colors text-gray-500 hover:text-gray-900 hover:bg-gray-100 disabled:opacity-30"}){(icon(symbol,"w-4 h-4"))}
    }}
    div class="flex-1 overflow-y-auto bg-[#FAFAF8]"{div id="rich-editor" class="tiptap ProseMirror focus:outline-none min-h-[60vh] px-10 py-8" role="textbox" aria-label="富文本正文" contenteditable="true" data-placeholder=(if admin{"开始写作……，输入 / 可唤出快捷菜单"}else{"在这里写正文……，输入 / 可唤出快捷菜单"}){}}
    div class="flex items-center gap-4 px-10 py-2 border-t border-gray-100 bg-white text-[11px] text-gray-400 font-mono"{span id="char-count"{"0 字"}span class="w-px h-3 bg-gray-200"{}span class="flex items-center gap-1"{(icon("clock","w-3 h-3"))span id="read-time"{"约 1 分钟阅读"}}}
    }
    textarea id="article-content" name="content" class="w-full flex-1 p-6 leading-8" rows="18" aria-label="文章正文" placeholder="文章正文"{(field(p,"content"))}
    }
    article id="preview-pane" class="flex-1 overflow-auto bg-white p-6 post-content" hidden{}
    }
    }}
}
