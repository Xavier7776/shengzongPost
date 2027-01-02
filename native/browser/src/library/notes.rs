use super::*;
mod backup;
mod compose;
mod graph;
mod history;
mod home;
mod inbox;
mod learn;
mod shelf;
use web_sys::{HtmlDocument, HtmlElement, Node};

thread_local! {
    static DIRTY: Cell<bool> = const { Cell::new(false) };
    static BUSY: Cell<bool> = const { Cell::new(false) };
    static GENERATION: Cell<u32> = const { Cell::new(0) };
    static COUNT_TIMER: Cell<Option<i32>> = const { Cell::new(None) };
    static SAVE_TIMER: Cell<Option<i32>> = const { Cell::new(None) };
    static SEARCH_TIMER: Cell<Option<i32>> = const { Cell::new(None) };
    static SEARCH_QUERY: std::cell::RefCell<String> =
        const { std::cell::RefCell::new(String::new()) };
    static COUNT_CB: Closure<dyn FnMut()> = Closure::new(|| {
        COUNT_TIMER.set(None);
        count();
    });
    static SAVE_CB: Closure<dyn FnMut()> = Closure::new(|| {
        SAVE_TIMER.set(None);
        if DIRTY.get() && !BUSY.get() {
            run(save())
        }
    });
    static SEARCH_CB: Closure<dyn FnMut()> = Closure::new(|| {
        SEARCH_TIMER.set(None);
        let query = SEARCH_QUERY.with_borrow(Clone::clone);
        run(fetch_search(query))
    });
}
pub(super) fn text(t: &str) {
    let _ = doc()
        .unchecked_into::<HtmlDocument>()
        .exec_command_with_show_ui_and_value("insertText", false, t);
}
fn serialize(node: &Node, marks: &[Value], depth: usize) -> Outcome<Vec<Value>> {
    if depth > 32 {
        return Err("笔记嵌套过深，请简化格式。".into());
    }
    if node.node_type() == Node::TEXT_NODE {
        let t = node.node_value().unwrap_or_default();
        if t.is_empty() {
            return Ok(vec![]);
        }
        let mut v = json!({"type":"text","text":t});
        if !marks.is_empty() {
            v["marks"] = json!(marks)
        }
        return Ok(vec![v]);
    }
    let Some(e) = node.dyn_ref::<Element>() else {
        return Ok(vec![]);
    };
    let tag = e.tag_name();
    let mut m = marks.to_vec();
    let kind = if depth == 0 {
        "doc"
    } else {
        match tag.as_str() {
            "P" | "DIV" => "paragraph",
            "H1" | "H2" | "H3" | "H4" | "H5" | "H6" => "heading",
            "UL" => "bulletList",
            "OL" => "orderedList",
            "LI" => "listItem",
            "BLOCKQUOTE" => "blockquote",
            "HR" => "horizontalRule",
            "BR" => "hardBreak",
            "PRE" => "codeBlock",
            t => {
                let mark = match t {
                    "B" | "STRONG" => "bold",
                    "I" | "EM" => "italic",
                    "U" => "underline",
                    "STRIKE" | "S" => "strike",
                    "CODE" => "code",
                    _ => "",
                };
                if !mark.is_empty() && !m.iter().any(|v| v["type"] == mark) {
                    m.push(json!({"type":mark}))
                }
                ""
            }
        }
    };
    for style in crate::clipboard::styles(e) {
        let kind = match style {
            "strong" => "bold",
            "em" => "italic",
            "u" => "underline",
            _ => "strike",
        };
        if !m.iter().any(|mark| mark["type"] == kind) {
            m.push(json!({"type":kind}))
        }
    }
    let mut children = vec![];
    if kind == "codeBlock" {
        let t = e.text_content().unwrap_or_default();
        if !t.is_empty() {
            children.push(json!({"type":"text","text":t}))
        }
    } else {
        let list = e.child_nodes();
        for i in 0..list.length() {
            if let Some(n) = list.get(i) {
                children.extend(serialize(&n, &m, depth + 1)?)
            }
        }
    }
    if kind.is_empty() {
        return Ok(children);
    }
    if kind == "paragraph" && children.len() == 1 && children[0]["type"] == "hardBreak" {
        children.clear()
    }
    // Browsers can insert bare inline nodes into a root, list item or quotation.
    if matches!(kind, "doc" | "listItem" | "blockquote") {
        let mut blocks = vec![];
        let mut inline = vec![];
        for child in children {
            if child["type"] == "text" || child["type"] == "hardBreak" {
                inline.push(child);
                continue;
            }
            if !inline.is_empty() {
                blocks.push(json!({"type":"paragraph","content":inline}));
                inline.clear()
            }
            blocks.push(child)
        }
        if !inline.is_empty() {
            blocks.push(json!({"type":"paragraph","content":inline}))
        }
        if blocks.is_empty() {
            blocks.push(json!({"type":"paragraph"}))
        }
        children = blocks;
    }
    let mut v = json!({"type":kind});
    match kind {
        "heading" => v["attrs"] = json!({"level":tag[1..].parse::<u8>().unwrap_or(2)}),
        "orderedList" => v["attrs"] = json!({"start":attr(e,"start").parse::<i32>().unwrap_or(1)}),
        "codeBlock" => v["attrs"] = json!({"language":e.get_attribute("data-language")}),
        _ => {}
    }
    if kind == "doc" || !children.is_empty() {
        v["content"] = Value::Array(children)
    }
    Ok(vec![v])
}
fn id(host: &Element) -> String {
    attr(host, "data-id")
}
fn revision(host: &Element) -> u32 {
    attr(host, "data-revision").parse().unwrap_or_default()
}
fn count() {
    if let Some(e) = find("#note-editor") {
        caption(
            "#characters",
            &format!(
                "{} 字",
                e.text_content()
                    .unwrap_or_default()
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .count()
            ),
        )
    }
}
async fn write(host: &Element) -> Outcome<()> {
    let rev = revision(host);
    if rev > 0 && !DIRTY.get() {
        return Ok(());
    }
    if id(host).is_empty() {
        set(host, "data-id", uuid()?)
    }
    let editor = el("#note-editor")?;
    let body = if rev > 0 && !editor.has_attribute("data-edited") {
        serde_json::from_str::<Value>(&attr(host, "data-body")).map_err(|_| "无法读取笔记正文")?
    } else {
        serialize(&editor, &[], 0)?.remove(0)
    };
    let quiz: Value =
        serde_json::from_str(&attr(host, "data-quiz")).map_err(|_| "无法读取自测题")?;
    let title = value("#note-title").replace(['\r', '\n'], " ");
    let data = json!({"type":"save","id":id(host),"revision":rev,"draft":{"title":title,"folder":value("#folder"),"body":body,"quiz":quiz}});
    let generation = GENERATION.get();
    caption("#save", "保存中…");
    let result = post(false, data).await?;
    set(host, "data-revision", &result["revision"]);
    if rev == 0 {
        win().history()?.replace_state_with_url(
            &JsValue::NULL,
            "",
            Some(&format!("/notes?id={}", id(host))),
        )?;
        caption("#delete-note", "删除笔记");
        show("#versions", true);
    }
    DIRTY.set(generation != GENERATION.get());
    caption(
        "#save",
        if DIRTY.get() {
            "待保存"
        } else {
            "已保存"
        },
    );
    notify("");
    Ok(())
}
async fn save() -> Outcome<()> {
    if BUSY.replace(true) {
        return Err("正在保存，请稍候。".into());
    }
    let result = async {
        let host = el("#notes-host")?;
        loop {
            write(&host).await?;
            if !DIRTY.get() {
                break;
            }
        }
        Ok(())
    }
    .await;
    BUSY.set(false);
    if result.is_err() {
        caption("#save", "重试保存")
    }
    result
}
fn cancel_timer(slot: &'static std::thread::LocalKey<Cell<Option<i32>>>) {
    if let Some(id) = slot.replace(None) {
        win().clear_timeout_with_handle(id);
    }
}
fn changed() {
    DIRTY.set(true);
    caption("#save", "待保存");
    GENERATION.set(GENERATION.get().wrapping_add(1));
    cancel_timer(&COUNT_TIMER);
    COUNT_CB.with(|cb| {
        if let Ok(id) = win().set_timeout_with_callback_and_timeout_and_arguments_0(
            cb.as_ref().unchecked_ref(),
            250,
        ) {
            COUNT_TIMER.set(Some(id));
        }
    });
    cancel_timer(&SAVE_TIMER);
    SAVE_CB.with(|cb| {
        if let Ok(id) = win().set_timeout_with_callback_and_timeout_and_arguments_0(
            cb.as_ref().unchecked_ref(),
            750,
        ) {
            SAVE_TIMER.set(Some(id));
        }
    });
}
pub(super) async fn attach(url: String) -> Outcome<()> {
    let host = el("#notes-host")?;
    if find("#inbox:not([hidden])").is_some() {
        return inbox::stage(url).await;
    }
    if find("#note-editor").is_some() {
        save().await?
    } else {
        let new_id = uuid()?;
        post(false,json!({"type":"save","revision":0,"id":new_id,"draft":{"title":"","folder":"","quiz":[],"body":{"type":"doc","content":[{"type":"paragraph"}]}}})).await?;
        set(&host, "data-id", new_id)
    }
    let image = uuid()?;
    let result = post(
        false,
        json!({"type":"attach","id":id(&host),"imageId":image,"image":url}),
    )
    .await?;
    if result.get("duplicate").is_some() {
        return Err("该截图已保存在笔记中。".into());
    }
    if find("#note-editor").is_none() {
        go(&format!("/notes?id={}", id(&host)));
        return Ok(());
    }
    let b = doc().create_element("button")?;
    b.set_class_name("thumb");
    set(&b, "data-image", &image);
    let img = doc().create_element("img")?;
    set(&img, "src", url);
    b.append_child(&img)?;
    el("#images")?.append_child(&b)?;
    set(&host, "data-right", true);
    Ok(())
}
async fn action(button: Element) -> Outcome<()> {
    let host = el("#notes-host")?;
    if let Some(op) = button.get_attribute("data-format-dialog") {
        if let Err(e) = home::format(&op).await {
            caption("#format-status", &e.as_string().unwrap_or_default());
        }
        return Ok(());
    }
    if host.has_attribute("data-library") && shelf::click(&button).await? {
        return Ok(());
    }
    if home::click(&button)? {
        return Ok(());
    }
    if button.has_attribute("data-inbox") {
        return inbox::action(&button).await;
    }
    if button.has_attribute("data-map") {
        return graph::action(&button).await;
    }
    if button.matches("[data-tab],[data-learn]")? {
        return learn::action(&button, &host).await;
    }
    if let Some(op) = button.get_attribute("data-backup") {
        return backup::action(&op).await;
    }
    let zoom = el("#zoom")?.dyn_into::<HtmlDialogElement>()?;
    if button.matches("#versions,#versions-close,[data-version]")? {
        return history::action(&button, &host).await;
    }
    if let Some(op) = button.get_attribute("data-recycle") {
        let row = button.closest("[data-trash]")?.ok_or("已刷新")?;
        let item: Value =
            serde_json::from_str(&attr(&row, "data-trash")).map_err(|_| "请刷新回收站")?;
        if op == "purge"
            && !win().confirm_with_message("永久删除这篇笔记和所有截图？此操作无法撤销。")?
        {
            return Ok(());
        }
        collection("recovery", json!({"type":op,"items":[item]})).await?;
        win().location().reload()?;
        return Ok(());
    }
    if let Some(image) = button.get_attribute("data-image") {
        set(&zoom, "data-selected", image);
        if let Some(img) = button.query_selector("img")? {
            set(&el("#zoom img")?, "src", attr(&img, "src"))
        }
        return zoom.show_modal();
    }
    if let Some(cmd) = button.get_attribute("data-format") {
        el("#note-editor")?.dyn_into::<HtmlElement>()?.focus()?;
        let d = doc().unchecked_into::<HtmlDocument>();
        if matches!(cmd.as_str(), "h2" | "blockquote" | "pre") {
            d.exec_command_with_show_ui_and_value("formatBlock", false, &cmd)?;
        } else {
            d.exec_command(&cmd)?;
        }
        return Ok(());
    }
    if let Some(panel) = button.get_attribute("data-panel") {
        if panel == "images" {
            learn::tab("截图").await?;
            return inbox::open().await;
        }
        let mobile = win().inner_width()?.as_f64().unwrap_or_default() < 900.;
        if panel == "focus" {
            let on = attr(&button, "aria-pressed") != "true";
            set(&button, "aria-pressed", on);
            for k in ["left", "right"] {
                set(&host, &format!("data-{k}"), !on && !mobile)
            }
        } else {
            let key = if panel == "left" {
                "data-left"
            } else {
                "data-right"
            };
            let open = panel == "images" || attr(&host, key) != "true";
            set(&host, key, open);
            if open && mobile {
                set(
                    &host,
                    if key == "data-left" {
                        "data-right"
                    } else {
                        "data-left"
                    },
                    false,
                )
            }
        }
        return Ok(());
    }
    match button.id().as_str() {
        "save" => save().await?,
        "upload-note" => input("#note-upload").ok_or("无法打开上传")?.click(),
        "close-zoom" => zoom.close(),
        "detach" => {
            if win().confirm_with_message("移除这张截图？")? {
                save().await?;
                let image = attr(&zoom, "data-selected");
                let result=post(false,json!({"type":"detach","id":id(&host),"revision":revision(&host),"imageId":image})).await?;
                set(&host, "data-revision", &result["revision"]);
                el(&format!("[data-image='{image}']"))?.remove();
                zoom.close();
            }
        }
        "read-note" => {
            let editor = el("#note-editor")?;
            let read = attr(&editor, "contenteditable") == "true";
            set(&editor, "contenteditable", !read);
            show(".tools", !read);
            el("#note-title")?.toggle_attribute_with_force("readonly", read)?;
            button.set_text_content(Some(if read { "编辑" } else { "阅读" }))
        }
        "delete-note" => {
            if !BUSY.get() && win().confirm_with_message("确定删除这篇笔记？")? {
                if revision(&host) > 0 {
                    post(
                        false,
                        json!({"type":"delete","id":id(&host),"revision":revision(&host)}),
                    )
                    .await?;
                }
                DIRTY.set(false);
                go("/notes?list")
            }
        }
        _ => {
            let a = attr(&button, "data-action");
            match a.as_str() {
                "create" => go("/notes?new"),
                "browse" => go("/notes?list"),
                "upload" => input("#note-upload").unwrap().click(),
                "review" => return learn::tab("复习").await,
                "知识总结" | "薄弱点" | "学习路径" => {
                    let source = el(&format!("template[data-overview-view='{a}']"))?
                        .dyn_into::<web_sys::HtmlTemplateElement>()?;
                    let panel = source
                        .content()
                        .query_selector("section")?
                        .ok_or("未找到学习概览")?;
                    let current = button.closest("section")?.ok_or("未找到学习概览")?;
                    current.set_inner_html(&panel.inner_html());
                    if let Some(active) = current.query_selector("nav [aria-pressed=true]")? {
                        let options = web_sys::FocusOptions::new();
                        options.set_prevent_scroll(true);
                        active
                            .dyn_into::<web_sys::HtmlElement>()?
                            .focus_with_options(&options)?;
                    }
                }
                _ => return learn::home(&a, &host).await,
            }
        }
    }
    Ok(())
}
pub fn init() -> Outcome<()> {
    home::init()?;
    shelf::init()?;
    backup::init()?;
    graph::init()?;
    learn::init()?;
    let host = el("#notes-host")?;
    let width = win().inner_width()?.as_f64().unwrap_or_default();
    if width < 1100. {
        set(&host, "data-right", false)
    }
    if width < 900. {
        set(&host, "data-left", false)
    }
    let size = win()
        .match_media("(max-width: 899px)")?
        .ok_or("无法判断窗口宽度")?;
    listen(&size, "change", |_| {
        if let Some(host) = find("#notes-host") {
            let narrow = win()
                .inner_width()
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or_default()
                < 900.;
            set(&host, "data-left", !narrow);
            set(&host, "data-right", false);
        }
    })?;
    count();
    listen(&doc(), "mousedown", |e| {
        if target(&e).is_some_and(|t| t.closest("[data-format]").ok().flatten().is_some()) {
            e.prevent_default()
        }
    })?;
    listen(&doc(), "input", |e| {
        if let Some(t) = target(&e) {
            if t.id() == "library-filter" {
                search(value("#library-filter"));
            } else if matches!(t.id().as_str(), "note-editor" | "note-title" | "folder") {
                if t.id() == "note-editor" {
                    set(&t, "data-edited", true)
                }
                changed()
            }
        }
    })?;
    listen(&win(), "beforeunload", |e| {
        if DIRTY.get() || BUSY.get() {
            e.prevent_default()
        }
    })?;
    listen(&doc(), "click", |e| {
        if let Some(t) = target(&e) {
            if let Ok(Some(b)) = t.closest("button") {
                run(action(b))
            } else if (BUSY.get() || DIRTY.get())
                && let Ok(Some(a)) = t.closest("a[href]")
            {
                e.prevent_default();
                run(async move {
                    save().await?;
                    go(&attr(&a, "href"));
                    Ok(())
                })
            }
        }
    })?;
    listen(&doc(), "keydown", move |e| {
        let Some(k) = e.dyn_ref::<KeyboardEvent>() else {
            return;
        };
        if (k.ctrl_key() || k.meta_key())
            && k.key().eq_ignore_ascii_case("s")
            && find("#note-editor").is_some()
        {
            e.prevent_default();
            run(save())
        } else if k.key() == "Escape"
            && win()
                .inner_width()
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or_default()
                < 900.
        {
            set(&host, "data-left", false);
            set(&host, "data-right", false)
        } else if k.key() == "/" && target(&e).is_some_and(|t| t.tag_name() == "BODY") {
            e.prevent_default();
            shelf::focus_search()
        }
    })
}

async fn collection(path: &str, mut body: Value) -> Outcome<Value> {
    body["owner"] = json!(owner());
    let r = account::request(&format!("/api/admin/notes/{path}"), "POST", &body, None).await?;
    let result = account::data(&r).await?;
    if !r.ok() {
        return Err(result["error"].as_str().unwrap_or("请刷新后再试。").into());
    }
    Ok(result)
}
fn mark_empty_list(any: bool, has_query: bool) {
    if let Some(list) = find("#note-results") {
        let _ = list.toggle_attribute_with_force("data-empty-list", !any);
    }
    show("#no-note-match", !any && has_query);
    show("#note-empty", !any && !has_query);
}
fn local_filter(query: &str) {
    let needle = query.trim().to_lowercase();
    let words: Vec<&str> = needle.split_whitespace().collect();
    let mut any = false;
    for entry in elements("[data-entry]") {
        let shown = if words.is_empty() {
            true
        } else {
            let text = entry.text_content().unwrap_or_default().to_lowercase();
            words.iter().all(|w| text.contains(w))
        };
        any |= shown;
        visible(&entry, shown);
        if words.is_empty() {
            if let Ok(Some(s)) = entry.query_selector("[data-summary-text]") {
                visible(&s, true);
            }
            if let Ok(Some(s)) = entry.query_selector("[data-excerpt]") {
                s.set_text_content(Some(""));
                visible(&s, false);
            }
        }
    }
    mark_empty_list(any, !words.is_empty());
}
async fn fetch_search(query: String) -> Outcome<()> {
    let trimmed = query.trim();
    if trimmed != value("#library-filter").trim() || trimmed.is_empty() {
        return Ok(());
    }
    let hits = collection("library", json!({"type":"search","query":trimmed})).await?;
    if trimmed != value("#library-filter").trim() {
        return Ok(());
    }
    let rows: std::collections::HashMap<_, _> = hits
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|h| Some((h["id"].as_str()?, h["excerpt"].as_str()?)))
        .collect();
    let mut any = false;
    for entry in elements("[data-entry]") {
        let excerpt = rows.get(attr(&entry, "data-entry").as_str());
        let shown = excerpt.is_some();
        any |= shown;
        visible(&entry, shown);
        let text = excerpt.copied().unwrap_or_default().trim();
        if let Some(s) = entry.query_selector("[data-summary-text]")? {
            visible(&s, text.is_empty());
        }
        if let Some(s) = entry.query_selector("[data-excerpt]")? {
            s.set_text_content(Some(text));
            visible(&s, !text.is_empty());
        }
    }
    mark_empty_list(any, true);
    Ok(())
}
fn search(query: String) {
    local_filter(&query);
    cancel_timer(&SEARCH_TIMER);
    if query.trim().is_empty() {
        SEARCH_QUERY.with_borrow_mut(String::clear);
        return;
    }
    SEARCH_QUERY.with_borrow_mut(|s| *s = query);
    SEARCH_CB.with(|cb| {
        if let Ok(id) = win().set_timeout_with_callback_and_timeout_and_arguments_0(
            cb.as_ref().unchecked_ref(),
            260,
        ) {
            SEARCH_TIMER.set(Some(id));
        }
    });
}
