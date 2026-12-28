use super::*;
use crate::layout::{icon, segment};
use axum::extract::RawQuery;
use maud::{Markup, html};

pub(super) const BUTTON: &str = "px-3 py-2 text-xs font-bold rounded-xl bg-gray-100 hover:bg-blue-50 hover:text-blue-600 transition-colors";
pub(super) const PRIMARY: &str = "px-4 py-2 text-xs font-bold rounded-xl bg-blue-600 text-white hover:bg-blue-700 transition-colors";
const STYLE: &str = "#management [hidden]{display:none!important}#management button:disabled{opacity:.5}#management [aria-pressed=true]{background:#2563eb;color:white}#management input:not([type=checkbox],[type=file]),#management textarea,#management select{padding:10px 12px;border:1px solid #e5e7eb;border-radius:10px;background:white;width:100%}#management label{font-size:13px;color:#4b5563}#management .admin-bar{display:flex;align-items:center;gap:8px;flex-wrap:wrap}#management .post-panel{display:grid;grid-template-columns:1fr 260px;gap:24px;margin:28px auto;width:min(92%,1180px)}#management .post-panel:has(#preview-pane:not([hidden])){grid-template-columns:1fr 1fr 230px}#management #article-content{font:16px/1.8 system-ui;padding:24px;min-height:58vh}#management #article-title{font-size:24px;font-weight:bold}#management .preview{padding:24px;background:white;border-radius:12px;overflow-wrap:anywhere}#management .admin-row{display:flex;align-items:center;flex-wrap:wrap;gap:12px;padding:18px 24px;background:white;border:1px solid #e5e7eb;border-radius:16px;margin-bottom:12px}#management .admin-row:hover{border-color:#bfdbfe}#admin-message{position:fixed;z-index:60;top:12px;left:50%;transform:translateX(-50%);border-radius:8px;color:#991b1b;background:#fee2e2;padding:10px 16px}@media(max-width:800px){#management .post-panel,#management .post-panel:has(#preview-pane:not([hidden])){grid-template-columns:1fr}#management>div>header{flex-wrap:wrap;gap:12px;padding:18px}#management .admin-row{padding:14px}}";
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
    let posts:Vec<Value>=sqlx::query_scalar("SELECT to_jsonb(a) FROM (SELECT p.id,p.slug,p.title,p.excerpt,p.tags,p.published,p.created_at,p.updated_at,p.author_id,u.name AS author_name FROM posts p LEFT JOIN users u ON p.author_id=u.id ORDER BY p.created_at DESC) a").fetch_all(&db).await?;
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
    @for (key,label) in [("","全部"),("published","已发布"),("draft","草稿")]{a class=(BUTTON) aria-pressed=(status==key) href=(link(key,tag)){(label)}}
    }
    @for v in rows(&filtered["tags"]){@let name=v.as_str().unwrap_or_default();
    a class=(BUTTON) aria-pressed=(tag==name) href=(link(status,if tag==name{""}else{name})){(name)}}
    span class="ml-auto text-xs text-gray-400 font-mono"{(indices.len())" / "(posts.len())}
    button class=(BUTTON) data-operation="select"{"全选"}
    }
    @if indices.is_empty(){p class="text-center py-24 text-gray-400"{"没有符合条件的文章"}}
    @for idx in indices{
    @let p=&posts[idx.as_u64().unwrap()as usize];@let slug=field(p,"slug");@let live=p["published"]==true;
    article.admin-row data-slug=(slug){
    input type="checkbox" aria-label=(format!("选择 {}",field(p,"title"))) class="w-5 h-5";
    div class="flex-1 min-w-0"{div.admin-bar{span class=(if live{"text-xs font-bold text-emerald-600"}else{"text-xs font-bold text-gray-400"}){(if live{"已发布"}else{"草稿"})}
    small class="text-gray-400"{(field(p,"created_at").get(..10).unwrap_or(""))" · "(field(p,"author_name"))}}
    h2 class="font-bold my-2"{a href=(format!("/admin/edit/{}",segment(slug))){(field(p,"title"))}}
    div.admin-bar{@for t in rows(&p["tags"]).iter().take(3){a class="text-xs px-2 rounded-md bg-gray-100 text-gray-500" href=(link(status,t.as_str().unwrap_or_default())){(t.as_str().unwrap_or_default())}}}}
    div.admin-bar{
    @if live{a class=(BUTTON) href=(format!("/blog/{}",segment(slug))){"查看"}}
    a class=(BUTTON) href=(format!("/admin/edit/{}",segment(slug))){"编辑"}
    button class=(BUTTON) data-operation=(if live{"unpublish"}else{"publish"}){(if live{"取消发布"}else{"发布"})}
    button class=(BUTTON) data-operation="delete"{"删除"}
    }
    }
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
        html! {
                        div id="admin-editor" data-original=(field(&p,"slug")) data-expected=(field(&p,"updated_at")){
                        header class="admin-bar bg-white border-b border-gray-100 px-4 py-3"{
                        a href="/admin" aria-label="返回后台"{(icon("arrow-left","w-4 h-4"))}
                        h1 class="text-sm font-black text-gray-600 tracking-widest flex-1"{(title)}
                        button class=(BUTTON) data-operation="preview"{"分屏预览"}
                        button class=(BUTTON) data-operation="draft"{"存草稿"}
                        button class=(PRIMARY) data-operation="save"{"发布"}
                        }
                        div.post-panel{
                        div class="space-y-3"{input id="article-title" maxlength="300" placeholder="文章标题" value=(field(&p,"title"));div.admin-bar{(media::control("article","插入图片"))button class=(BUTTON) data-operation="rich" aria-pressed="false"{"富文本"}button class=(BUTTON) data-operation="source" aria-pressed="true"{"源码"}
        @if field(&p,"slug").starts_with("daily-learn-"){button class=(BUTTON) data-operation="edition"{"修订精读"}}}
        div id="rich-mode" hidden{
        div.admin-bar role="toolbar" aria-label="富文本工具"{@for (key,label) in [("undo","撤销"),("redo","重做"),("bold","加粗"),("italic","斜体"),("underline","下划线"),("strikeThrough","删除线"),("p","正文"),("h2","二级标题"),("h3","三级标题"),("blockquote","引用"),("pre","代码块"),("insertUnorderedList","无序列表"),("insertOrderedList","有序列表"),("createLink","链接"),("unlink","取消链接"),("table","插入表格"),("row","增加行"),("column","增加列"),("removeFormat","清除格式")]{
        button type="button" data-rich=(key) class=(BUTTON){(label)}
        }}
        div.prose id="rich-editor" role="textbox" aria-label="富文本正文" contenteditable="true" aria-multiline="true"{}
        }
        style{"#rich-mode{background:white;border:1px solid #e5e7eb;border-radius:12px}#rich-mode .admin-bar{gap:4px;padding:10px;border-bottom:1px solid #eef1f4}#rich-mode .admin-bar button{padding:4px 7px;font-size:13px}#rich-editor{min-height:52vh;padding:24px;outline:0;overflow:auto;line-height:1.85;overflow-wrap:anywhere}#rich-editor:focus{box-shadow:inset 0 0 0 2px #bfdbfe}#admin-editor table{border-collapse:collapse;width:100%}#admin-editor :is(td,th){padding:8px;border:1px solid #cbd5e1;min-width:4em}#rich-editor pre{background:#f1f5f9;padding:16px;white-space:pre-wrap}#rich-editor :is(h2,h3){font-weight:bold;font-size:1.25em;margin:16px 0}#rich-editor ul{list-style:disc;padding-left:22px}#rich-editor ol{list-style:decimal;padding-left:22px}#rich-editor blockquote{border-left:4px solid #cbd5e1;padding-left:14px}"}
        dialog id="edition-modal" class="rounded-xl p-6 m-auto w-full max-w-3xl"{
        h2{"修订精读"}label{"修订说明" input id="correction" minlength="10" maxlength="1000";}label{"结构化正文" textarea id="edition-json" rows="16" spellcheck="false"{}}
        p id="edition-error" role="alert"{}div.admin-bar{button class=(BUTTON) data-operation="edition-close"{"取消"}button class=(PRIMARY) data-operation="edition-save"{"确认修订"}}}
        textarea id="article-content" aria-label="文章正文" placeholder="开始写作…"{(field(&p,"content"))}}
                        article.preview.prose id="preview-pane" hidden{}
                        aside class="space-y-3"{
                        label{"URL Slug" input id="article-slug" maxlength="160" value=(field(&p,"slug"));}
                        label{"摘要" textarea id="excerpt" rows="4"{(field(&p,"excerpt"))}}
                        label{"标签" input id="tags" placeholder="用逗号分隔" value=(rows(&p["tags"]).iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "));}
                        label{"封面图片" input id="cover" value=(field(&p,"cover_image"));}(media::control("cover","上传封面"))
                        label{"作者" select id="author"{option value=""{"默认作者"}@for a in &authors{option value=(a["id"]) selected[p["author_id"]==a["id"]]{(field(a,"name"))}}}}
                        (media::control("markdown","添加 Markdown 附件"))
                div id="attachments"{@for att in rows(&p["attachments"]){p class="flex items-center justify-between gap-2 text-sm" data-attachment=(att){(field(att,"filename")) button class="text-red-600" type="button" data-remove-attachment=""{"移除"}}}}
                        }
                        }
                        }
                        },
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
    page(
        &uri,
        title,
        html! {
        header class="admin-bar bg-white border-b border-gray-100 px-8 py-5"{a href="/admin"{(icon("arrow-left","w-5 h-5"))}h1 class="font-black text-xl"{(title)}}
        main class="max-w-4xl mx-auto px-8 py-10"{
        div class="admin-bar mb-6"{@for(k,v)in[("pending","待审核"),("approved","已通过"),("rejected","已拒绝"),("all","全部")]{
        button class=(BUTTON) data-queue=(k) aria-pressed=(k=="pending"){(v)" "(items.iter().filter(|i|k=="all"||i["status"]==k).count())}
        }}
        @for i in &items{article.admin-row data-status=(field(i,"status")) hidden[i["status"]!="pending"] data-endpoint=(format!("/api/{}/{}",if comments{"comments"}else{"edit-requests/all"},i["id"])){
        div class="w-full"{small class="text-gray-500"{(field(i,"user_name"))" · "(field(i,"post_slug"))" · "(field(i,"created_at").get(..10).unwrap_or_default())}
        @if !comments{h2 class="font-bold"{(field(i,"title"))}}
        p class="whitespace-pre-wrap break-words my-3"{(field(i,"content"))}
        @if !comments&&i["status"]=="pending"{textarea placeholder="审核备注" rows="2"{}}
        }
        @if comments||i["status"]=="pending"{button class=(PRIMARY) data-operation="approve"{"通过"}button class=(BUTTON) data-operation="reject"{"拒绝"}}
        @if comments{button class=(BUTTON) data-operation="remove"{"删除"}}
        }}
        }
        },
    )
}
