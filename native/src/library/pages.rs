use super::*;
mod notebook;
use crate::layout::icon;
use chrono::{Datelike, Duration as Span, Utc};
use maud::{Markup, PreEscaped, html};
use std::collections::BTreeSet;

fn document(n: &Value) -> Markup {
    let children = || html! {@for child in rows(&n["content"]){(document(child))}};
    match field(n, "type") {
        "text" => {
            let mut t = html! {(field(n,"text"))};
            for m in rows(&n["marks"]) {
                t = match field(m, "type") {
                    "bold" => html! {strong{(t)}},
                    "italic" => html! {em{(t)}},
                    "underline" => html! {u{(t)}},
                    "strike" => html! {s{(t)}},
                    "code" => html! {code{(t)}},
                    _ => t,
                }
            }
            t
        }
        "paragraph" => html! {p{(children())}},
        "heading" => match n["attrs"]["level"].as_u64() {
            Some(1) => html! {h1{(children())}},
            Some(3) => html! {h3{(children())}},
            Some(4) => html! {h4{(children())}},
            Some(5) => html! {h5{(children())}},
            Some(6) => html! {h6{(children())}},
            _ => html! {h2{(children())}},
        },
        "blockquote" => html! {blockquote{(children())}},
        "bulletList" => html! {ul{(children())}},
        "orderedList" => html! {ol start=(n["attrs"]["start"].as_i64().unwrap_or(1)){(children())}},
        "listItem" => html! {li{(children())}},
        "codeBlock" => {
            html! {pre data-language=(field(&n["attrs"],"language")){code{(children())}}}
        }
        "hardBreak" => html! {br;},
        "horizontalRule" => html! {hr;},
        _ => children(),
    }
}
fn overview(items: &[Value], mode: &str, data: &Value, ai: bool) -> Result<Markup> {
    let day = Utc::now() + Span::hours(8);
    let date = format!(
        "{}月{}日 · 星期{}",
        day.month(),
        day.day(),
        ["一", "二", "三", "四", "五", "六", "日"][day.weekday().num_days_from_monday() as usize]
    );
    let mut styles = json!({});
    for k in
        "page intro stats quick actions note empty cover point weak step privacy".split_whitespace()
    {
        styles[k] = json!(k)
    }

    layout::view(
        "ui.overview",
        json!({"date":date,"styles":styles,"primary":"primary","count":items.len(),"view":mode,
 "data":data,"ai":ai,"shortcuts":true}),
        |s| {
            if s == "shortcuts" {
                return html! {
                    a href="/notes?list"{(icon("notebook",""))"全部笔记"}
                    button data-panel="images"{(icon("image-plus",""))"截图"}
                    button data-format-dialog="open"{(icon("clipboard-pen-line",""))"文字排版"}
                    a href="/notes?graph"{(icon("network",""))"知识图谱"}
                    button data-tab="问答"{(icon("message-square",""))"AI 问答"}
                };
            }
            let name = match s {
                "calendar" => "calendar-days",
                "arrow" => "arrow-right",
                "book" => "book-marked",
                "completed" => "circle-check",
                "due" => "clock-3",
                "route" => "route",
                "chevron" => "chevron-right",
                k => k,
            };
            icon(name, "")
        },
    )
}
fn css(s: &str) -> String {
    let mut css = String::new();
    let mut rest = s;
    while let Some((a, b)) = rest.split_once(":global(") {
        css.push_str(a);
        let (name, tail) = b.split_once(')').expect("CSS selector");
        css.push_str(name);
        rest = tail
    }
    css.push_str(rest);
    css
}
pub(super) async fn notes(
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    Query(p): Params,
) -> Result<Response> {
    let c = auth.config()?;
    let uid = match owner(c, &h, false).await {
        Ok(id) => id,
        Err(Failure(StatusCode::UNAUTHORIZED, _)) => {
            return Ok(layout::page(
                "/notes",
                "知屿 · 学习笔记",
                if std::env::var("MINDSTACK_PREVIEW_READONLY").as_deref() == Ok("1") {
                    html! {main class="p-8"{"预览环境只读，访客笔记空间仅在正式站开放。"}}
                } else {
                    html! {main id="new-visitor" class="p-8"{"正在打开笔记…"}}
                },
            )?
            .into_response());
        }
        Err(e) => return Err(e),
    };
    // Positive owners have desk access. Visitors and explicit notebook links stay here.
    if uid > 0 && p.is_empty() {
        return Ok(Redirect::temporary("/study").into_response());
    }
    let browse = p.contains_key("list") || p.get("view").is_some_and(|v| v == "library");
    let managing = browse
        && !["new", "id", "graph", "trash"]
            .iter()
            .any(|k| p.contains_key(*k));
    let active_folder = p.get("folder").map(String::as_str).unwrap_or_default();
    let items = storage::entries_for_list(&c.db, uid, managing.then_some(active_folder)).await?;
    let selected = p
        .get("id")
        .and_then(|id| items.iter().find(|i| field(i, "id") == id));
    if p.contains_key("id") && selected.is_none() {
        return Err(missing());
    }
    let id = selected.map(|i| field(i, "id")).unwrap_or_default();
    let n = if id.is_empty() {
        json!({"revision":0,"quiz":[],"folder":p.get("folder")})
    } else {
        storage::note(&c.db, uid, id).await?
    };
    let editing = selected.is_some() || p.contains_key("new");
    let trash = p.contains_key("trash");
    let recycled = if trash {
        collection::trash(&c.db, uid).await?
    } else {
        vec![]
    };
    let folders: BTreeSet<_> = items
        .iter()
        .map(|i| field(i, "folder"))
        .filter(|s| !s.is_empty())
        .collect();
    let standard = [
        "Java 学习",
        "LeetCode 算法学习",
        "论文实验结果",
        "论文答辩 / 开题答辩",
        "论文答辩 / 正式答辩",
        "待定",
    ];
    let directory = standard
        .iter()
        .copied()
        .chain(
            folders
                .iter()
                .copied()
                .filter(|name| !standard.contains(name)),
        )
        .collect::<Vec<_>>();
    let mode = p.get("view").map(String::as_str).unwrap_or("知识总结");
    let graph = p.contains_key("graph");
    let is_overview = !graph && !editing && !browse && !trash;
    let summary = if is_overview {
        learning::overview(&c.db, uid).await?
    } else {
        Value::Null
    };
    let home = if is_overview {
        overview(&items, mode, &summary, ai_available(uid))?
    } else {
        html! {}
    };
    let summary_attr = is_overview.then(|| summary.to_string());
    let body_attr = (editing && !id.is_empty()).then(|| n["body"].to_string());
    let nodes: Vec<_> = items
        .iter()
        .map(|n| json!({"id":n["id"],"title":title(n),"folder":n["folder"]}))
        .collect();
    let edges = if graph {
        learning::edges(&c.db, uid).await?
    } else {
        vec![]
    };
    Ok(layout::page("/notes","知屿 · 学习笔记",html!{
 style{(PreEscaped(css(include_str!("../../../features/notes/notes.module.css"))))
 @if is_overview{(PreEscaped(include_str!("../../../features/notes/overview.module.css").replace(".quick button",".quick :is(button,a)")))}
 (PreEscaped(include_str!("learning.css")))
 @if !browse&&!trash{(PreEscaped(include_str!("../../../shared/ui/focusTimer.module.css")))}
 (PreEscaped(include_str!("notebook.css")))
 @if managing{(PreEscaped(include_str!("shelf.css")))}
 @if graph{(PreEscaped(format!("@scope (.graph) {{ {} }}",include_str!("../../../features/notes/graph.module.css").replace(".graph",":scope"))))}
 ".root [hidden]{display:none!important}.root .navRow a{flex:1;justify-content:start;padding:6px 10px;overflow:hidden}.root .navRow a span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.root .navRow[data-current=true] a{background:var(--tint);color:var(--accent)}.root #folder{min-width:0;width:25%;border:0}.root .meta .state{margin-left:auto}.root .tools{overflow:auto}.root .tools button{flex:none}.root .content .title{field-sizing:content}.root .index a{justify-content:start}.root .index a small{margin-left:auto}.root .thumb img{max-height:180px;object-fit:contain}"}
 main.root id="notes-host" data-library[managing] data-nodes=(json!(nodes)) data-summary=[summary_attr] data-owner=(uid) data-id=(id) data-revision=(n["revision"]) data-quiz=(n["quiz"]) data-body=[body_attr] data-left="true" data-right=(editing&&!graph) data-embedded="false"{
 @if managing{button.shelfMask data-dismiss-shelf="" aria-label="关闭侧栏"{}}
 aside.side aria-label="笔记目录"{
 header{a.brand href="/notes?overview" aria-label="知屿，返回学习主页"{@if managing{(notebook::brand())}@else{(icon("mountain",""))}"知屿"}button data-panel="left" title="收起目录"{(icon("chevrons-left",""))}}
 a.primary href=(format!("/notes?new&folder={}",layout::segment(active_folder))) title="新建笔记"{(icon("plus",""))"新建笔记"}
 @if !managing{a.search href="/notes?list"{(icon("search",""))"全文搜索" kbd{"/"}}}
 div.index{
 a href="/notes?overview" aria-current=(!editing&&!graph&&!browse&&!trash){(icon(if managing{"house"}else{"book-open"},""))"学习主页"}
 @if managing{a.librarySearch href="/notes?list#library-filter"{(icon("search",""))"全文搜索" kbd{"/"}}}
 button data-panel="images"{(icon("image-plus",""))"截图整理"}
 button data-format-dialog="open"{(icon("clipboard-pen-line",""))"AI 文字排版"}
 button data-tab="问答"{(icon("message-square",""))"AI 问答"}
 a href="/notes?graph" aria-current=(graph){(icon("network",""))"知识图谱"}
 h2{"目录" button id="new-folder" title="新建目录" aria-label="新建目录"{(icon("plus",""))}}
 a href="/notes?list" aria-current=(browse&&active_folder.is_empty()){(icon("notebook",""))"全部笔记" small{(items.len())}}
 @for f in &directory{
 @if f==&standard[3]{button.branch id="defense-folders" aria-expanded="true"{(icon("chevron-down",""))span{"论文答辩"}}}
 @let count=items.iter().filter(|n|field(n,"folder")==*f).count();
 a href=(format!("/notes?list&folder={}",layout::segment(f))) title=(f) data-directory=(f) aria-current=(browse&&active_folder==*f) class=(if f.starts_with("论文答辩 / "){"child"}else{""}){(icon("folder",""))span{(f.trim_start_matches("论文答辩 / "))}@if count>0{small{(count)}}}
 }
 div id="local-folders"{}
 h2{"最近编辑"}
 @for i in items.iter().take(20){div.navRow data-current=(i["id"]==id){a href=(format!("/notes?id={}",field(i,"id"))){(icon("file-text",""))span{(title(i))}}}}
 @if items.is_empty(){p{"还没有笔记"}}
 }
 div.safety{a href="/notes?trash"{(icon("trash-2",""))"回收站"}button data-backup="open"{(icon("download",""))"完整备份"}}
 div.exits{@if uid>0{a.back href="/study"{"工作台首页"(icon("arrow-up-right",""))}}a.back href="/"{"博客首页"(icon("arrow-up-right",""))}}
 }
 @if graph{
 article.graph id="knowledge" data-edges=(json!(edges)){
 header.meta{button.openLeft data-panel="left" title="笔记目录"{(icon("panel-left",""))} a href="/notes?overview" aria-label="关闭知识图谱"{(icon("arrow-left",""))}strong{"知识图谱"}small{(items.len())" 篇 · "(edges.len())" 条关联"}button.openRight data-panel="right" title="AI 助手"{(icon("panel-right",""))}}
 div.grid{section{
 div.bar{div.search{label{(icon("search",""))input id="graph-search" type="search" aria-label="搜索图谱" placeholder="搜索图谱";}div id="graph-matches" hidden{}}
 select id="graph-folder" aria-label="图谱目录"{option value="*"{"全部目录"}@for f in &folders{option value=(format!("={f}")){(f)}}option value="="{"未分类"}}
 button data-map="near" aria-pressed="false"{"仅相邻"}}
 div.canvas id="graph-canvas"{div.world id="graph-world"{}@if items.is_empty(){p{"保存笔记后，图谱会在这里出现。"}}}
 footer{small{i{}"双向关联" i{}"目录归属"}@for (k,name,sym) in [("minus","缩小","minus"),("reset","恢复自动布局","rotate-ccw"),("fit","适应画布","maximize"),("plus","放大","plus")]{button data-map=(k) title=(name){(icon(sym,""))}}}
 }aside.detail id="graph-detail"{}}
 }
 }@else{
 article.paper{
 div.meta data-list=(browse){
 button.openLeft data-panel="left" title="笔记目录"{(icon("panel-left",""))}
 @if managing{(notebook::trail(active_folder))}@else if editing||browse||trash{a.returnHome href="/notes?overview" title="返回学习主页"{(icon("arrow-left",""))}}
 @if editing{
 input id="folder" value=(field(&n,"folder")) maxlength="60" list="folders" placeholder="未分类" aria-label="目录";
 datalist id="folders"{@for f in &directory{option value=(f){}}}
 button.state id="save" title="保存笔记 (Ctrl+S)" aria-live="polite"{(if id.is_empty(){"尚未保存"}else{"已保存"})}
 button.versionButton id="versions" title="历史版本" hidden[id.is_empty()]{(icon("history",""))"历史版本"}
 button.readToggle id="read-note"{(icon("book-open",""))"阅读"}
 button.focus data-panel="focus" title="专注模式"{(icon("maximize",""))}
 }@else{
 @if !managing{b{(if trash{"回收站"}else if browse{"笔记管理"}else{"学习主页"})}}
 span.identity{@if managing{(icon("lock-keyhole",""))}(if uid<0{"访客空间 · 仅此浏览器"}else{"私人空间"})}
 }
 @if !browse&&!trash{button.compact id="open-clock" title="窗景专注"{(icon("timer",""))span id="clock-text"{"30:00"}}}
 @if !editing{
 @if !browse&&!trash{a.newMobile.manage href="/notes?list"{(icon("notebook",""))"笔记管理"}}
 a.newMobile.create href=(format!("/notes?new&folder={}",layout::segment(active_folder))){(icon("plus",""))"新建笔记"}
 }
 button.openRight title="AI 助手" data-panel="right"{(icon(if managing{"sparkles"}else{"panel-right"},""))span{"AI 助手"}}
 }
 p.error id="notice" role="alert" hidden{}
 div.scroll data-overview[!editing&&!browse&&!trash]{
 @if editing{
 div.content{
 textarea.title id="note-title" rows="1" maxlength="120" placeholder="未命名笔记"{(field(&n,"title"))}
 div.noteActions{div.info{(icon("clock-3",""))(field(&n,"updated").get(..10).unwrap_or("尚未保存")) i{"·"} span id="characters"{}}
 button.delete id="delete-note"{(icon("trash-2",""))(if id.is_empty(){"取消新建"}else{"删除笔记"})}}
 div.tools role="toolbar" aria-label="文字格式"{
 button data-learn="format" title="AI 排版"{"AI 排版"}
 @for (cmd,name,label) in [("bold","bold","加粗"),("italic","italic","斜体"),("underline","underline","下划线"),("strikeThrough","strikethrough","删除线"),("h2","heading-2","标题"),("insertUnorderedList","list","无序列表"),("insertOrderedList","list-ordered","有序列表"),("blockquote","quote","引用"),("pre","code","代码块"),("undo","undo","撤销"),("redo","redo","重做")]{button data-format=(cmd) title=(label){(icon(name,""))}}
 }
 div.body{div.ProseMirror id="note-editor" contenteditable="true" role="textbox" aria-label="笔记正文" aria-multiline="true"{@if id.is_empty(){p{br;}}@else{(document(&n["body"]))}}}
 @if !rows(&n["quiz"]).is_empty(){details.quiz{summary{"自测题"}@for q in rows(&n["quiz"]){details{summary{(field(q,"question"))}p{(field(q,"answer"))}}}}}
 }
 }@else if trash{
 div.content{h2{"回收站"}@if recycled.is_empty(){p.hint{"回收站为空"}}
 @for row in &recycled{div.navRow data-trash=(row){
 div style="flex:1"{strong{(title(row))}p.hint{(field(row,"folder"))" · "(field(row,"deleted").get(..10).unwrap_or(""))}}
 button data-recycle="restore"{"恢复"}button.delete data-recycle="purge"{"永久删除"}
 }}}
 }@else if browse{
 (notebook::render(&items,active_folder))
 }@else{(home)

 @for view in ["知识总结","薄弱点","学习路径"]{
 template data-overview-view=(view){(overview(&items,view,&summary,ai_available(uid))?)}
 }}
 }
 }
 }
 aside.assistant aria-label="AI 助手"{
 header{strong{"AI 助手"}button data-panel="right" title="收起助手"{(icon("panel-right",""))}}
 nav.tabs aria-label="笔记助手功能"{@for tab in ["截图","关联","问答","复习"]{button aria-pressed=(tab=="截图") data-tab=(tab){(tab)}}}
 div.inside id="captures"{
 input type="file" id="note-upload" accept="image/jpeg,image/png,image/webp" hidden;
 button.drop id="upload-note" aria-label="上传截图"{(icon("image-plus","photos"))"粘贴或拖入截图"}
 p.hint{"点击原图查看或分析"}
 select aria-label="分析模式" id="ai-style"{@for s in ["智能整理","讲透原理","考点速记"]{option{(s)}}}
 div id="analysis"{}
 button data-inbox="toggle" aria-expanded="false"{"待处理截图"}
 div id="inbox" hidden{}
 div id="images"{@for i in rows(&n["images"]){button.thumb data-image=(i.as_str().unwrap_or("")){img loading="lazy" alt="笔记截图" src=(format!("/api/admin/notes?id={id}&imageId={}",i.as_str().unwrap_or("")));}}}
 }
 div.inside id="learn-panel" hidden{}
 }
 dialog.window id="timer-window" aria-label="窗景专注" style="background-image:url(/study-window.webp)"{
 button.close id="close-clock"{(icon("arrow-down-right",""))"收起窗景"}
 div.glass{p role="status" id="clock-status"{"准备专注"}div role="timer" id="clock-full"{"30:00"}
 div.controls{select id="clock-duration" aria-label="专注时长"{@for n in [15,25,30,45,60]{option value=(n) selected[n==30]{(n)" 分钟"}}}
 button id="clock-toggle"{"开始专注"}button id="clock-reset" title="重置计时"{(icon("rotate-ccw",""))}}}}
 dialog.modal.history id="format-dialog" aria-label="AI 文字排版"{
 header{"AI 文字排版" button data-format-dialog="close" aria-label="关闭文字排版"{(icon("x",""))}}
 div.formatBody{
 p.hint{"文字留在本地。选择 AI 排版后才会发送给模型。"}
 div.actions{button data-format-dialog="raw"{"原文"}button data-format-dialog="preview"{"排版预览"}}
 textarea id="format-source" maxlength="16000" aria-label="待排版文字" placeholder="在这里粘贴答辩题、问答记录或学习资料…" {}
 section id="format-preview" hidden aria-label="排版预览"{}
 p.hint id="format-status" role="status"{}
 div.actions{label{"目录" select id="format-folder" aria-label="排版目录"{option value=""{"自动归档"}@for f in &directory{option value=(f) selected[active_folder==*f]{(f)}}}}
 @if editing{select id="format-method" aria-label="保存方式"{option value="new"{"新建笔记"}option value="append"{"追加到当前笔记"}}}}
 div.actions{@if uid>0||std::env::var("NOTES_GUEST_AI").as_deref()==Ok("true"){button data-format-dialog="ai"{"AI 排版"}}
 button.primary data-format-dialog="commit" id="format-commit"{"预览排版"}}
 }}
 dialog.modal.history id="backup-panel" aria-label="完整备份"{
header{"完整备份" button data-backup="close" aria-label="关闭窗口"{(icon("x",""))}}
div style="padding:20px;display:grid;gap:16px"{
p{"包含笔记、回收站、原图、历史版本、关联、复习和问答记录。请妥善保管文件。"}
button.primary data-backup="export"{(icon("download",""))"下载完整备份"}
p{"选取知屿备份查看内容。替换前会先下载当前空间的备份，确认后才写入。"}
input type="file" hidden accept=".json,application/json" id="backup-file";
button data-backup="pick"{(icon("upload",""))"选择备份文件"}
p role="status" id="backup-status"{}
button.primary data-backup="restore" hidden{"备份当前数据并继续"}
}}
dialog.modal.history id="note-versions" aria-label="历史版本"{
 header{"历史版本" button id="versions-close" title="关闭" aria-label="关闭"{(icon("x",""))}}
 div id="versions-list"{}
 }
 dialog.modal id="zoom"{img alt="截图原图";footer{button.primary data-learn="analyze"{"AI 分析"}button id="detach"{"移除截图"}button id="close-zoom"{"关闭"}}}
 }
 })?.into_response())
}
fn title(i: &Value) -> &str {
    let t = field(i, "title");
    if t.trim().is_empty() {
        "未命名笔记"
    } else {
        t
    }
}

const PRIMARY: &str = "inline-flex items-center justify-center gap-2 rounded-lg bg-blue-600 text-white px-4 py-2 font-semibold hover:bg-blue-700";
pub(super) async fn questions(
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    uri: Uri,
    Query(p): Params,
) -> Result<Response> {
    let c = auth.config()?;
    let exp = uri.path().ends_with("/experiments");
    let uid = match admin(c, &h).await {
        Ok(id) => id,
        Err(Failure(StatusCode::UNAUTHORIZED, _)) => {
            return Ok(Redirect::temporary(if exp {
                "/admin/login?from=experiments"
            } else {
                "/admin/login?from=questions"
            })
            .into_response());
        }
        Err(e) => return Err(e),
    };
    if !exp {
        let target = match p.get("mode").map(String::as_str) {
            Some("practice") => "/study?view=practice",
            Some("mistakes") => "/study?view=mistakes",
            _ => "/study?view=bank",
        };
        return Ok(Redirect::temporary(target).into_response());
    }
    let panel = question_panel(c, uid, true, &p).await?;
    Ok(layout::page(uri.path(),"实验结果对比",html!{div class="relative mx-auto min-h-dvh max-w-6xl px-5 pb-16 pt-24 text-[#252a34] sm:px-6 sm:pb-24 sm:pt-28"{(panel)}})?.into_response())
}
pub(crate) async fn question_panel(
    c: &Config,
    uid: i32,
    exp: bool,
    p: &HashMap<String, String>,
) -> Result<Markup> {
    let (attempts, correct): (i64, i64) = if exp {
        (0, 0)
    } else {
        sqlx::query_as("SELECT COALESCE(SUM(attempts),0)::bigint,COALESCE(SUM(correct),0)::bigint FROM study_practice_events WHERE user_id=$1 AND study_date=(now() AT TIME ZONE 'Asia/Shanghai')::date").bind(uid).fetch_one(&c.db).await?
    };
    let records:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',id,'q',q,'a',a,'c',c,'project',project,'fav',fav,'archived',archived,'mistakes',mistakes,'revision',revision,'qCount',jsonb_array_length(images->'q'),'aCount',jsonb_array_length(images->'a')) FROM private_questions WHERE user_id=$1 AND (project='实验结果对比')=$2 ORDER BY created_at DESC,id").bind(uid).bind(exp).fetch_all(&c.db).await?;
    let title = if exp {
        "实验结果对比"
    } else {
        "我的题库"
    };
    let practice = p.get("mode").is_some_and(|s| s == "practice");
    let add = html! {button data-bank="add" data-primary class=(format!("inline-flex min-h-12 items-center justify-center gap-2 rounded-lg px-3.5 py-2 text-sm font-semibold transition-colors disabled:cursor-not-allowed disabled:opacity-50 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-blue-600 bg-blue-600 text-white enabled:hover:bg-blue-700 {}",if exp{"!min-h-10"}else{""})){(icon("plus",""))(if exp{"添加记录"}else{"添加题目"})}};
    Ok(html! {
    style{(PreEscaped(format!("@scope (:has(> #bank-host)) {{ {} }}",css(include_str!("../../../features/questions/bank.module.css")))))
    "@media(min-width:768px){#bank-host[data-exp=true] .tabs{display:none}}#bank-host .thumbs:empty{display:none}#bank-host [hidden]{display:none!important}#bank-host .prose{white-space:pre-wrap;overflow-wrap:anywhere}#bank-host :is(input:not([type=file]),textarea):is(.field){display:block;width:100%;padding:10px;border:1px solid #cbd5e1;border-radius:8px}#bank-host .content img{max-width:100%;max-height:420px}.bank .pager{display:flex;flex-wrap:wrap}.bank .actions{display:flex;flex-wrap:wrap}.bank .answer .prose{width:100%}.bank .card header{display:flex;justify-content:end}.bank .actions [aria-pressed=true]{color:#1d4ed8}"}
    section.bank id="bank-host" data-layout=(if exp{"split"}else{"list"}) data-directory="false" data-owner=(uid) data-practice=(practice) data-mistakes=(p.get("mode").is_some_and(|s|s=="mistakes")) data-exp=(exp) aria-label="题屿" data-simple=(!exp){
    input type="file" id="question-import" accept=".json,application/json" hidden;
    @if exp{
    header class="flex flex-wrap items-end justify-between gap-x-2 gap-y-3 border-b border-slate-200 pb-5 sm:gap-x-6 sm:pb-6"{
    div{h1 class="text-[2.25rem] font-bold leading-tight tracking-tight text-[#142034] sm:text-5xl"{(title)}p class="mt-2 text-sm leading-6 text-slate-600"{(records.len())" 条记录 · "(records.iter().map(|n|field(n,"c")).collect::<BTreeSet<_>>().len())" 个分类"}}
    div class="flex flex-wrap items-center gap-1 sm:gap-2"{a.back href="/study/questions"{(icon("arrow-left",""))"我的题库"}
    button data-bank="import"{(icon("upload",""))"导入"}button data-bank="export" disabled[records.is_empty()]{(icon("download",""))"导出"}(add)}}
    }@else{div.deskHeader{div{h1{"刷题"}span.stats role="status"{"今日已刷 " strong{(attempts)}" 道，答对 " strong{(correct)}" 道"}}
    div{@if !records.is_empty(){button.create data-bank="add"{(icon("plus",""))"添加题目"}button.begin data-bank="practice"{(icon("shuffle",""))"开始刷题"}
    details class="relative"{summary class="cursor-pointer" aria-label="更多题库操作"{(icon("ellipsis",""))}
    div class="absolute right-0 z-10 w-36 rounded-xl bg-white p-2 shadow-lg"{button data-bank="import"{"导入备份"}button data-bank="export"{"导出备份"}a.back href="/study/questions/experiments"{"实验结果对比"}}}}}}}
    @if exp{
    @if records.is_empty(){p class="py-16 text-center text-slate-500"{"暂无实验记录"}}@else{
    div.tabs class="md:hidden"{span id="experiment-count"{}button data-bank="toc" aria-label="实验目录" aria-expanded="false"{"实验目录"}}
    div.content class="md:mt-6"{
    aside.toc aria-label="实验目录"{h2{"实验目录 " small{(records.len())" 条"}}@for (idx,i) in records.iter().enumerate(){button data-jump=(idx) aria-pressed=(idx==0){small{(format!("{:02}",idx+1))}span{(if i["q"]==""{field(i,"c")}else{field(i,"q")})}}}}
    div.reader{
    @for (idx,i) in records.iter().enumerate(){
    article.card data-item=(i) data-index=(idx) hidden[idx>0]{
    @for side in ["q","a"]{div class=(if side=="q"{"cover"}else{"answer"}){
    @if side=="q"{header{span{(field(i,"c"))}button data-bank="edit"{(icon("pencil",""))"编辑"}}h2.prose{(if i["q"]==""{field(i,"c")}else{field(i,"q")})}}@else{div.prose{(field(i,"a"))}}
    @for index in 0..i[format!("{side}Count")].as_u64().unwrap_or_default(){img loading="lazy" data-picture=(index) alt="实验配图" src=(format!("/api/admin/questions?id={}&revision={}&side={side}&index={index}",field(i,"id"),i["revision"]));}
    }}
    }}
    footer.pager{button data-bank="prev"{(icon("arrow-left",""))"上一条"}span id="position"{}button data-bank="next"{"下一条"(icon("arrow-right",""))}}
    }}}
    }@else if records.is_empty(){
    div.welcome{div.paper{(icon("book-open",""))}h2{"添加第一道题"}p{"把截图拖到这里，或直接粘贴剪贴板里的图片。"}div class="flex flex-wrap items-center justify-center gap-3"{(add)button data-bank="import"{(icon("upload",""))"导入备份"}}}
    }@else{
    div.filters{label.search{(icon("search",""))input id="question-search" placeholder="搜索题目或答案" aria-label="搜索题目或答案";kbd{"/"}}
    div.selects{@for (key,label) in [("project","项目"),("c","分类")]{label{select id=(format!("by-{key}")) aria-label=(format!("按{label}筛选")){option value=""{"全部"(label)}
    @for v in records.iter().map(|v|field(v,key)).collect::<BTreeSet<_>>(){option value=(v){(if v.is_empty(){"未分项目"}else{v})}}}(icon("chevron-down",""))}}}
    div.modes{@for (mode,label,name) in [("split","分栏","panel-left"),("list","列表","list"),("card","卡片","book-open")]{button data-mode=(mode) aria-pressed=(mode=="list"){(icon(name,""))span{(label)}}}}
    }
    nav.tabs aria-label="题目筛选"{@for (key,name) in [("all","全部"),("fav","收藏"),("mistakes","错题本"),("archived","已归档")]{button data-group=(key) aria-pressed=(key=="all"){(name)" " span{}}}button data-bank="expand"{"全部展开"}}
    div.content{
    aside.toc hidden aria-label="题目目录"{h2{"题目目录"}@for (idx,i) in records.iter().enumerate(){button data-jump=(idx){small{(idx+1)}span{(field(i,"q").lines().next().unwrap_or("图片题"))}}}}
    div.reader{p.empty id="no-results" hidden{"暂无匹配题目"}
    @for (idx,i) in records.iter().enumerate(){
    article.row data-open="false" data-item=(i) data-index=(idx){
    header{button data-bank="toggle" aria-expanded="false"{b{(format!("{:02}",idx+1))}span{(if i["q"]==""{"图片题"}else{field(i,"q")})}small{(field(i,"project"))" "(field(i,"c")) i data-count=""{@if i["mistakes"]!=0{" · 错 "(i["mistakes"])" 次"}}}(icon("chevron-down",""))}
    div.actions{@for (cmd,name,label) in [("fav","star","收藏"),("archive","archive","归档"),("edit","pencil","编辑"),("delete","trash-2","删除")]{button data-bank=(cmd) title=(label) aria-label=(label) aria-pressed=((cmd=="fav"&&i["fav"]==true)||(cmd=="archive"&&i["archived"]==true)){(icon(name,""))}}}}
    @for side in ["q","a"]{
    div class=(if side=="q"{"cover"}else{"answer"}) hidden[side=="a"]{
    div.prose hidden[side=="q"]{(field(i,side))}
    @for index in 0..i[format!("{side}Count")].as_u64().unwrap_or_default(){img loading="lazy" data-side=(side) data-picture=(index) alt="题目配图" src=(format!("/api/admin/questions?id={}&revision={}&side={side}&index={index}",field(i,"id"),i["revision"]));}
    @if side=="a"&&i["archived"]!=true{button data-bank="mistake"{"答错了"}button data-bank="mastered"{"已掌握"}}
    }}
    }
    }
    footer.pager hidden{button data-bank="prev"{"上一题"}span id="position"{}button data-bank="reveal" data-primary class=(PRIMARY){"查看答案"}button data-bank="next"{"下一题"}}
    }
    }
    }
    p id="notice" role="alert" class="text-red-700" hidden{}
    dialog id="picture-zoom" style="max-width:94vw;max-height:94vh;margin:auto" {img alt="配图预览" style="max-height:84vh";button data-bank="close-zoom"{"关闭预览"}}
    dialog.editor id="question-form" aria-labelledby="editor-title"{
    header{h2 id="editor-title"{"添加题目"}button data-bank="cancel" aria-label="关闭"{(icon("x",""))}}
    @for (side,label,max) in [("q","题目",8000),("a","答案",32000)]{

    @let label=if exp{if side=="q"{"标题"}else{"结果"}}else{label};
    div.imageField data-side=(side){div.formLabel{label for=(side){(label)}
    button data-bank="paste-image" data-side=(side) aria-label=(format!("{label}从剪贴板粘贴")){(icon("clipboard-paste",""))"粘贴图片"}
    button data-bank="insert-image" data-side=(side) aria-label=(format!("{label}插入图片")){(icon("image-plus",""))"插入图片"}
    input type="file" id=(format!("{side}-files")) accept="image/png,image/jpeg,image/webp" data-upload=(side) multiple hidden;}
    textarea class="min-h-12 w-full min-w-0 rounded-lg border border-slate-500 bg-white px-3 py-2 text-base text-slate-900 placeholder:text-slate-500 hover:border-slate-600 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-blue-600" id=(side) rows=(if side=="q"{2}else{4}) maxlength=(max) placeholder=(format!("输入{label}，或拖入、粘贴图片")){}div.thumbs id=(format!("thumbs-{side}")){}}
    }
    div.fields{@if !exp{label{"归属项目" input class="min-h-12 w-full min-w-0 rounded-lg border border-slate-500 bg-white px-3 py-2 text-base text-slate-900 placeholder:text-slate-500 hover:border-slate-600 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-blue-600" id="project" maxlength="80" placeholder="选择或新建项目";}}label{"分类" input class="min-h-12 w-full min-w-0 rounded-lg border border-slate-500 bg-white px-3 py-2 text-base text-slate-900 placeholder:text-slate-500 hover:border-slate-600 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-blue-600" id="category" maxlength="50" placeholder="选择或新建分类";}}
    section.ocr id="ocr-panel" hidden aria-label="图片文字识别"{
    div class="flex flex-wrap items-center gap-3"{strong id="ocr-info" role="status"{"图片识别"}button data-ocr="retry"{"识别全部配图"}label{input id="ocr-auto" type="checkbox";" 自动 AI 排版"}}
    p class="text-sm text-gray-500"{"在本机识别中英文。开启自动排版后仅将识别文字发送至 OpenCode Go。"}
    div id="ocr-preview" hidden{
    pre id="ocr-result" style="white-space:pre-wrap;max-height:11rem;overflow:auto;padding:12px;background:white"{}
    label{input id="ocr-remove" type="checkbox";" 移除本批配图"}
    button data-ocr="original" hidden{"对照原文"}button data-ocr="accept"{"填入原文"}
    }}
    p{"仅本人可见 · 每条限 8 张图，压缩后共 2.7 MB 以内"}p id="q-error" role="alert" hidden{}
    footer{@if super::ai_available(uid){button data-bank="format"{"AI 排版"}}button data-bank="cancel"{"取消"}button type="submit" id="again" data-bank="again" class="inline-flex min-h-12 items-center justify-center gap-2 rounded-lg px-3.5 py-2 text-sm font-semibold transition-colors disabled:cursor-not-allowed disabled:opacity-50 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-blue-600 border border-slate-300 bg-white text-slate-700 enabled:hover:border-blue-400 enabled:hover:text-blue-700 !min-h-10"{"保存并继续"}button data-primary class="inline-flex min-h-12 items-center justify-center gap-2 rounded-lg px-3.5 py-2 text-sm font-semibold transition-colors disabled:cursor-not-allowed disabled:opacity-50 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-blue-600 bg-blue-600 text-white enabled:hover:bg-blue-700 !min-h-10" data-bank="save"{"保存"}}
    }
    }
    })
}
