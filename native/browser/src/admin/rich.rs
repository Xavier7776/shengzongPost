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
            let r = send("/api/admin/preview", "POST", json!({"content":text})).await?;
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
        editor()?.focus()?
    }
    Ok(())
}
pub(super) fn init() -> Outcome {
    let Some(area) = find("#rich-editor") else {
        return Ok(());
    };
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
