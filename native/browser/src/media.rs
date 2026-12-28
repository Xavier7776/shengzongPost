use super::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{File, FormData, Headers, HtmlTextAreaElement, RequestInit, Response};
type Outcome = Result<(), JsValue>;
fn attach(data: &Value) -> Outcome {
    let list = find("#attachments").ok_or("请重新打开编辑器")?;
    let p = doc().create_element("p")?;
    p.set_class_name("flex items-center justify-between gap-2 text-sm");
    p.set_text_content(data["filename"].as_str());
    p.set_attribute("data-attachment", &data.to_string())?;
    let b = doc().create_element("button")?;
    b.set_attribute("type", "button")?;
    b.set_class_name("text-red-600");
    b.set_attribute("data-remove-attachment", "")?;
    b.set_text_content(Some("移除"));
    p.append_child(&b)?;
    list.append_child(&p)?;
    list.set_attribute("data-changed", "")
}
fn insert(selector: &str, url: &str) -> Outcome {
    if selector == "#article-content" && find("#rich-mode:not([hidden])").is_some() {
        return admin::rich::image(url);
    }
    let area = find(selector)
        .ok_or("找不到正文")?
        .dyn_into::<HtmlTextAreaElement>()?;
    let raw = area.value();
    let snippet = if raw.trim_start().starts_with('<') {
        let img = doc().create_element("img")?;
        img.set_attribute("src", url)?;
        img.set_attribute("alt", "")?;
        img.outer_html()
    } else {
        format!("\n\n![]({url})\n\n")
    };
    area.set_range_text(&snippet)?;
    area.dispatch_event(&Event::new("input")?)?;
    area.focus()
}
async fn upload(kind: &str, file: File) -> Outcome {
    let endpoint = match kind {
        "post" | "cover" | "article" => "/api/posts/image",
        "avatar" => "/api/user/avatar",
        "submission" | "submission-cover" => "/api/user/upload",
        "slide" => "/api/slides/upload",
        "gallery" => "/api/gallery/upload",
        "project" => "/api/projects/upload",
        "markdown" => "/api/upload-md",
        "cursor" => "/api/admin/shop/cursors/upload",
        _ => return Err("上传目标无效".into()),
    };
    let max = match kind {
        "avatar" => 5,
        "cursor" => 8,
        _ => 10,
    };
    if file.size() > f64::from(max * 1024 * 1024) {
        return Err(format!("文件不能超过 {max} MB").into());
    }
    let form = FormData::new()?;
    form.append_with_blob_and_filename("file", &file, &file.name())?;
    if kind == "cursor" {
        let key = input("[data-column=key]").ok_or("请填写 key")?.value();
        if key.trim().is_empty() {
            return Err("请先填写 key".into());
        }
        form.append_with_str("key", &key)?
    }
    if kind == "gallery" {
        for key in ["title", "category", "tags", "description"] {
            if let Some(field) = input(&format!("#new-gallery [data-field={key}]")) {
                form.append_with_str(key, &field.value())?
            }
        }
    }
    if let Some(slug) = find("#admin-editor")
        .and_then(|e| e.get_attribute("data-original"))
        .filter(|s| !s.is_empty())
    {
        form.append_with_str("postSlug", &slug)?
    }
    let headers = Headers::new()?;
    if let Some(uid) = find("form[data-actor]").and_then(|e| e.get_attribute("data-actor")) {
        headers.set("x-account-id", &uid)?
    }
    let edit = find("#catalog-modal[open]").and_then(|el| el.get_attribute("data-edit-id"));
    let req = RequestInit::new();
    req.set_headers(&headers);
    req.set_method("POST");
    req.set_body(&form);
    let res = JsFuture::from(win().fetch_with_str_and_init(endpoint, &req))
        .await?
        .dyn_into::<Response>()?;
    let data = account::data(&res).await?;
    if matches!(kind, "project" | "cursor" | "slide")
        && (edit.is_none()
            || edit != find("#catalog-modal[open]").and_then(|el| el.get_attribute("data-edit-id")))
    {
        return Err("编辑对象已变更，未填入上传地址".into());
    }
    if !res.ok() {
        return Err(data["error"]
            .as_str()
            .unwrap_or("上传失败，请稍后重试")
            .into());
    }
    if matches!(kind, "post" | "gallery") {
        return win().location().reload();
    }
    let url = data["url"]
        .as_str()
        .filter(|s| s.starts_with("https://raw.githubusercontent.com/"))
        .ok_or("上传地址无效")?;
    match kind {
        "markdown" => attach(&data),
        "article" => insert("#article-content", url),
        "submission" => insert("#submission textarea[name=content]", url),
        _ => {
            let field = match kind {
                "avatar" => "#settings [name=avatar]",
                "submission-cover" => "#submission [name=cover_image]",
                "cover" => "#cover",
                "cursor" => "[data-column=sprite_url]",
                "project" => "[data-column=cover_image]",
                "slide" => "[data-column=img]",
                _ => return Err("未知字段".into()),
            };
            let el = input(field).ok_or("找不到图片地址输入框")?;
            el.set_value(url);
            el.dispatch_event(&Event::new("input")?)?;
            Ok(())
        }
    }
}
pub fn init() -> Outcome {
    if find("[data-asset]").is_none() {
        return Ok(());
    }
    listen(&doc(), "click", |e| {
        if let Some(el) = target(&e)
            && el.has_attribute("data-remove-attachment")
            && let Ok(Some(p)) = el.closest("[data-attachment]")
            && let Some(list) = find("#attachments")
        {
            p.remove();
            let _ = list.set_attribute("data-changed", "");
        }
    })?;
    listen(&doc(), "change", |e| {
        let Some(el) = target(&e).and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) else {
            return;
        };
        let Some(kind) = el.get_attribute("data-asset") else {
            return;
        };
        let Some(file) = el.files().and_then(|f| f.item(0)) else {
            return;
        };
        let Some(msg) = el
            .closest("[data-media]")
            .ok()
            .flatten()
            .and_then(|s| s.query_selector("[role=status]").ok().flatten())
        else {
            return;
        };
        el.set_disabled(true);
        let edit = find("#catalog-modal[open]").and_then(|el| el.get_attribute("data-edit-id"));
        msg.set_text_content(Some("上传中…"));
        spawn_local(async move {
            let result = upload(&kind, file).await;
            let text = match result {
                Ok(()) => "上传成功".to_owned(),
                Err(e) => e.as_string().unwrap_or_else(|| "上传失败，请重试。".into()),
            };
            if edit.is_none()
                || edit
                    == find("#catalog-modal[open]").and_then(|el| el.get_attribute("data-edit-id"))
            {
                msg.set_text_content(Some(&text));
            }
            el.set_value("");
            el.set_disabled(false)
        })
    })
}
