use super::*;
use web_sys::{ClipboardEvent, HtmlDocument, HtmlElement};
type Outcome = Result<(), JsValue>;
fn editor() -> Result<HtmlElement, JsValue> {
    find("#rich-editor")
        .ok_or("请重新打开编辑器")?
        .dyn_into()
        .map_err(Into::into)
}
fn sync() -> Outcome {
    let area = find("#article-content")
        .ok_or("找不到正文")?
        .dyn_into::<HtmlTextAreaElement>()?;
    let html = editor()?.inner_html();
    area.set_value(if html == "<br>" { "" } else { &html });
    refresh();
    Ok(())
}
fn exec(op: &str, arg: &str) -> Outcome {
    editor()?.focus()?;
    doc()
        .unchecked_into::<HtmlDocument>()
        .exec_command_with_show_ui_and_value(op, false, arg)?;
    sync()
}
pub(crate) fn image(url: &str) -> Outcome {
    let img = doc().create_element("img")?;
    img.set_attribute("src", url)?;
    img.set_attribute("alt", "")?;
    exec("insertHTML", &img.outer_html())
}
fn format(op: &str) -> Outcome {
    match op {
        "p" | "h2" | "h3" | "pre" | "blockquote" => exec("formatBlock", op),
        "createLink" => {
            if let Some(s) = win().prompt_with_message("输入链接地址")? {
                let url = web_sys::Url::new_with_base(&s, &win().location().href()?)?;
                if !matches!(url.protocol().as_str(), "http:" | "https:" | "mailto:") {
                    return Err("无效链接".into());
                }
                exec("createLink", &url.href())?
            }
            Ok(())
        }
        "video" => {
            if let Some(s) = win().prompt_with_message("输入 YouTube 或 Bilibili 视频网址")?
            {
                let url = mindstack::video::embed(&s)
                    .ok_or("请填写有效的 YouTube 或 Bilibili HTTPS 视频链接")?;
                let markup = maud::html! {div.video-embed-wrapper data-video-embed="" data-src=(s) data-provider=(if url.contains("bilibili.com"){"bilibili"}else{"youtube"}){iframe src=(url) title="嵌入视频" allowfullscreen{}}p{br;}};
                exec("insertHTML", &markup.into_string())?;
            }
            Ok(())
        }
        "image" => {
            if let Some(s) = win().prompt_with_message("输入图片网址")? {
                let url = web_sys::Url::new(&s)?;
                if !matches!(url.protocol().as_str(), "http:" | "https:") {
                    return Err("无效图片链接".into());
                }
                image(&url.href())?;
            }
            Ok(())
        }
        "inline" => {
            let selection = win().get_selection()?.ok_or("请先选择文字")?;
            let text = String::from(selection.to_string());
            if text.is_empty() {
                return Err("请先选择文字".into());
            }
            exec("insertHTML", &maud::html! {code{(text)}}.into_string())
        }
        "insertHorizontalRule" => exec(op, ""),
        "table" => exec(
            "insertHTML",
            "<table><tbody><tr><th>列一</th><th>列二</th></tr><tr><td><br></td><td><br></td></tr></tbody></table><p><br></p>",
        ),
        "row" | "column" => {
            let node = win()
                .get_selection()?
                .and_then(|s| s.anchor_node())
                .ok_or("请先选中单元格")?;
            let element = node
                .dyn_ref::<Element>()
                .cloned()
                .or_else(|| node.parent_element())
                .ok_or("请先选中单元格")?;
            let table = element.closest("table")?.ok_or("请先选中单元格")?;
            if !editor()?.contains(Some(&table)) {
                return Err("请先选中正文中的表格".into());
            }
            let rows = table.query_selector_all("tr")?;
            if op == "row" {
                let tr = element.closest("tr")?.ok_or("请先选择行")?;
                tr.insert_adjacent_html(
                    "afterend",
                    &format!(
                        "<tr>{}</tr>",
                        "<td><br></td>".repeat(tr.child_element_count() as usize)
                    ),
                )?
            } else {
                for i in 0..rows.length() {
                    if let Some(row) = rows.get(i) {
                        let r = row.dyn_into::<Element>()?;
                        r.insert_adjacent_html(
                            "beforeend",
                            if r.query_selector("th")?.is_some() {
                                "<th><br></th>"
                            } else {
                                "<td><br></td>"
                            },
                        )?
                    }
                }
            }
            sync()
        }
        "bold"
        | "italic"
        | "underline"
        | "strikeThrough"
        | "insertUnorderedList"
        | "insertOrderedList"
        | "removeFormat"
        | "undo"
        | "redo"
        | "unlink" => exec(op, ""),
        _ => Ok(()),
    }
}
async fn edition(op: &str) -> Outcome {
    let modal = find("#edition-modal")
        .ok_or("找不到修订窗口")?
        .dyn_into::<HtmlDialogElement>()?;
    let slug = find("#admin-editor")
        .and_then(|e| e.get_attribute("data-original"))
        .ok_or("文章不存在")?;
    let url = format!("/api/admin/learn/{slug}");
    if op == "edition-close" {
        modal.close();
        return Ok(());
    }
    if op == "edition" {
        let v = send(&url, "GET", Value::Null).await?;
        modal.set_attribute(
            "data-fingerprint",
            v["fingerprint"].as_str().ok_or("请刷新版本")?,
        )?;
        find("#edition-json")
            .ok_or("找不到修订窗口")?
            .dyn_into::<HtmlTextAreaElement>()?
            .set_value(&serde_json::to_string_pretty(&v["edition"]).map_err(|_| "文档无效")?);
        caption("#edition-error", "");
        return modal.show_modal();
    }
    let mut v: Value = serde_json::from_str(&val("#edition-json")).map_err(|_| "JSON 格式错误")?;
    let previous = modal
        .get_attribute("data-fingerprint")
        .ok_or("请重新打开版本")?;
    let summary = val("#correction");
    if summary.trim().encode_utf16().count() < 10 {
        return Err("修订说明至少需要 10 个字。".into());
    }
    let revisions = v["revisions"]
        .as_array_mut()
        .ok_or("仅支持第 2 版文档，请先补齐来源和修订记录。")?;
    let date = js_sys::Date::new_0().to_iso_string().as_string();
    revisions.push(json!({"correctedAt":date,"number":revisions.len()+1,"summary":summary,"previousFingerprint":previous}));
    if win().confirm_with_message("确认发布本次精读修订？")? {
        send(
            &url,
            "PATCH",
            json!({"edition":v,"previousFingerprint":previous}),
        )
        .await?;
        win().location().reload()?
    }
    Ok(())
}
pub(super) async fn preview(text: &str) -> Result<Value, JsValue> {
    let path = if find("#submission").is_some() {
        "/api/edit-requests/preview"
    } else {
        "/api/admin/preview"
    };
    let value = send(path, "POST", json!({"content":text})).await?;
    if text != val("#article-content") {
        return Err("正文已更新，请重新预览。".into());
    }
    Ok(value)
}
thread_local! {
    static TIMER:Cell<i32>=const{Cell::new(0)};
    static CALLBACK:Closure<dyn FnMut()>=Closure::new(|| {
        spawn_local(async {
            let text = val("#article-content");
            if let Ok(v) = preview(&text).await
                && let Some(p) = find("#preview-pane:not([hidden])")
            {
                p.set_inner_html(v["html"].as_str().unwrap_or_default())
            }
        })
    });
}
fn character_count() {
    if let Ok(edit) = editor() {
        let n = edit.text_content().unwrap_or_default().chars().count();
        caption("#char-count", &format!("{n} 字"));
        caption(
            "#read-time",
            &format!("约 {} 分钟阅读", n.div_ceil(300).max(1)),
        );
    }
}
fn refresh() {
    character_count();
    for button in elements("[data-rich=undo],[data-rich=redo]") {
        let _ = button.remove_attribute("disabled");
    }
    if find("#preview-pane:not([hidden])").is_none() {
        return;
    }
    win().clear_timeout_with_handle(TIMER.get());
    if let Ok(id) = CALLBACK.with(|cb| {
        win()
            .set_timeout_with_callback_and_timeout_and_arguments_0(cb.as_ref().unchecked_ref(), 350)
    }) {
        TIMER.set(id)
    }
}
pub(super) async fn mode(op: &str) -> Outcome {
    if op.starts_with("edition") {
        let r = edition(op).await;
        if let Err(e) = &r {
            caption("#edition-error", &e.as_string().unwrap_or_default())
        }
        return r;
    }
    let rich = op == "rich";
    if rich && find("#rich-mode[hidden]").is_some() {
        let text = val("#article-content");
        let html = if text.is_empty() {
            String::new()
        } else {
            let r = preview(&text).await?;
            if val("#article-content") != text {
                return Err("正文已更新，请重新切换。".into());
            }
            r["html"].as_str().ok_or("无法转换正文")?.to_owned()
        };
        editor()?.set_inner_html(&html)
    }
    for s in ["rich", "source"] {
        if let Some(b) = find(&format!("[data-operation={s}]")) {
            b.set_attribute("aria-pressed", if s == op { "true" } else { "false" })?
        }
    }
    show("#rich-mode", rich);
    show("#article-content", !rich);
    if rich {
        character_count();
        if doc()
            .active_element()
            .is_none_or(|e| e.tag_name() == "BODY")
        {
            editor()?.focus()?
        }
    }
    Ok(())
}
fn base36(mut n: u32) -> String {
    let mut digits = String::new();
    loop {
        digits.insert(0, char::from_digit(n % 36, 36).unwrap());
        n /= 36;
        if n == 0 {
            return digits;
        }
    }
}
fn title_slug(title: &str) -> String {
    let mut ascii = String::new();
    for ch in title.to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            ascii.push(ch)
        } else if (ch.is_whitespace() || matches!(ch, '_' | '-'))
            && !ascii.is_empty()
            && !ascii.ends_with('-')
        {
            ascii.push('-')
        }
    }
    if ascii.ends_with('-') {
        ascii.pop();
    }
    if ascii.len() >= 3 {
        ascii.truncate(80);
        return ascii;
    }
    let hash = title
        .chars()
        .map(|ch| base36(ch as u32))
        .collect::<String>();
    let suffix = base36((js_sys::Math::random() * 36u32.pow(4) as f64) as u32);
    format!("post-{}-{suffix:0>4}", &hash[..hash.len().min(12)])
}
fn generate_slug(manual: bool) {
    if let Some(slug) = input("#submission [name=slug]") {
        if !manual && slug.has_attribute("data-manual") {
            return;
        }
        let title = val("#submission [name=title]");
        if !title.trim().is_empty() {
            slug.set_value(&title_slug(&title));
            if manual {
                let _ = slug.set_attribute("data-manual", "");
            }
        }
    }
}
pub(super) fn init() -> Outcome {
    if let (Some(title), Some(slug), Some(button)) = (
        find("#submission[data-new=true] [name=title]"),
        find("#submission [name=slug]"),
        find("#slug-generate"),
    ) {
        listen(&title, "input", |_| generate_slug(false))?;
        listen(&slug, "input", move |e| {
            if let Some(el) = target(&e) {
                let _ = el.set_attribute("data-manual", "");
            }
        })?;
        listen(&button, "click", |_| generate_slug(true))?;
    }
    let Some(area) = find("#rich-editor") else {
        return Ok(());
    };
    if let Some(source) = find("#article-content") {
        listen(&source, "input", |_| refresh())?;
    }
    listen(&area, "input", |_| {
        let _ = sync();
    })?;
    listen(&area, "paste", |e| {
        e.prevent_default();
        if let Some(data) = e
            .dyn_ref::<ClipboardEvent>()
            .and_then(|e| e.clipboard_data())
        {
            if let Some(html) = crate::clipboard::content(&data, true) {
                let _ = exec("insertHTML", &html);
            } else if let Ok(text) = data.get_data("text/plain")
                && !text.is_empty()
            {
                let _ = exec("insertText", &text);
            }
        }
    })?;
    listen(&area, "drop", |e| e.prevent_default())?;
    listen(&area, "keydown", |e| {
        if let Some(k) = e.dyn_ref::<KeyboardEvent>()
            && (k.ctrl_key() || k.meta_key())
            && k.key().eq_ignore_ascii_case("s")
        {
            k.prevent_default();
            if let Some(b) = find("[data-operation=draft]") {
                b.unchecked_into::<HtmlElement>().click()
            }
        }
    })?;
    for button in elements(
        "[data-open-options],[data-close-options],#editor-options [data-operation],#editor-options [data-rich]",
    ) {
        let open = button.has_attribute("data-open-options");
        listen(&button, "click", move |_| {
            if let Some(dialog) =
                find("#editor-options").and_then(|el| el.dyn_into::<HtmlDialogElement>().ok())
            {
                if open {
                    let _ = dialog.show_modal();
                } else {
                    dialog.close();
                }
            }
        })?;
    }
    listen(&doc(), "mousedown", |e| {
        if target(&e).is_some_and(|t| t.has_attribute("data-rich")) {
            e.prevent_default()
        }
    })?;
    listen(&doc(), "click", |e| {
        if let Some(op) = target(&e).and_then(|t| t.get_attribute("data-rich"))
            && let Err(err) = format(&op)
        {
            caption("#admin-message", &err.as_string().unwrap_or_default());
            show("#admin-message", true)
        }
    })
}
