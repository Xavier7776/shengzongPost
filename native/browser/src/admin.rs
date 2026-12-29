use super::*;
pub(super) mod rich;
use wasm_bindgen_futures::spawn_local;
use web_sys::{HtmlSelectElement, HtmlTextAreaElement};

fn val(s: &str) -> String {
    let Some(el) = find(s) else {
        return String::new();
    };
    if let Some(v) = el.dyn_ref::<HtmlTextAreaElement>() {
        v.value()
    } else if let Some(v) = el.dyn_ref::<HtmlSelectElement>() {
        v.value()
    } else {
        input(s).map(|e| e.value()).unwrap_or_default()
    }
}
fn selected() -> Vec<String> {
    elements("[data-slug] input:checked")
        .iter()
        .filter_map(|e| {
            e.closest("[data-slug]")
                .ok()
                .flatten()?
                .get_attribute("data-slug")
        })
        .collect()
}
fn update() {
    let n = selected().len();
    show("#batch", n > 0);
    caption("#selection", &format!("已选择 {n} 篇"))
}
async fn send(url: &str, method: &str, v: Value) -> Result<Value, JsValue> {
    let r = account::request(url, method, &v, None).await?;
    let data = account::data(&r).await?;
    if !r.ok() {
        return Err(data["error"]
            .as_str()
            .unwrap_or("操作失败，请重试。")
            .into());
    }
    Ok(data)
}
async fn handle(b: &Element, cmd: &str) -> Result<(), JsValue> {
    if matches!(cmd, "save" | "draft" | "catalog-save") && find("[data-asset]:disabled").is_some() {
        return Err("正在上传文件，请稍后保存。".into());
    }
    if cmd.starts_with("pet-") {
        return pets(b, cmd).await;
    }
    if cmd.starts_with("catalog-") || cmd == "copy-url" {
        return catalog(b, cmd).await;
    }
    match cmd {
        "rich" | "source" | "edition" | "edition-close" | "edition-save" => {
            return rich::mode(cmd).await;
        }
        "select" | "clear" => {
            let all = elements("[data-slug] input");
            let check = cmd != "clear" && selected().len() != all.len();
            for el in all {
                el.unchecked_into::<HtmlInputElement>().set_checked(check)
            }
            update();
            return Ok(());
        }
        "draft" | "save" | "preview" => {
            let editor = find("#admin-editor").ok_or("找不到编辑器")?;
            let original = editor.get_attribute("data-original").unwrap_or_default();
            let content = val("#article-content");
            if cmd == "preview" {
                if find("#preview-pane[hidden]").is_none() {
                    show("#preview-pane", false);
                    b.set_text_content(Some("分屏预览"));
                    return Ok(());
                }
                let v = rich::preview(&content).await?;
                if let Some(p) = find("#preview-pane") {
                    p.set_inner_html(v["html"].as_str().unwrap_or_default());
                    show("#preview-pane", true);
                    b.set_text_content(Some("关闭预览"))
                }
                return Ok(());
            }
            let slug = val("#article-slug");
            let title = val("#article-title");
            if slug.trim().is_empty() || title.trim().is_empty() || content.trim().is_empty() {
                return Err("请填写标题、Slug 和正文。".into());
            }
            let tags: Vec<String> = val("#tags")
                .split([',', '，'])
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect();
            let mut v = json!({"slug":slug.trim(),"title":title.trim(),"content":content,"tags":tags,"excerpt":val("#excerpt"),"published":cmd=="save","author_id":val("#author").parse::<i32>().ok()});
            if find("#attachments[data-changed]").is_some() {
                v["attachments"] = Value::Array(
                    elements("[data-attachment]")
                        .iter()
                        .map(|e| {
                            serde_json::from_str(
                                &e.get_attribute("data-attachment").unwrap_or_default(),
                            )
                            .map_err(|_| "附件数据无效")
                        })
                        .collect::<Result<Vec<Value>, _>>()?,
                );
            }
            let cover = val("#cover");
            if !cover.is_empty() {
                v["cover_image"] = json!(cover)
            }
            if original.is_empty() {
                send("/api/posts", "POST", v).await?;
            } else {
                v["expected"] = json!(editor.get_attribute("data-expected"));
                let url = format!(
                    "/api/posts/{}",
                    js_sys::encode_uri_component(&original)
                        .as_string()
                        .unwrap_or_default()
                );
                send(&url, "PATCH", v).await?;
            }
            go("/admin");
            return Ok(());
        }
        "delete" | "publish" | "unpublish" => {
            let slugs = if let Some(article) = b.closest("[data-slug]")? {
                vec![article.get_attribute("data-slug").ok_or("文章不存在")?]
            } else {
                selected()
            };
            if cmd == "delete"
                && !win().confirm_with_message(&format!(
                    "确定删除这 {} 篇文章？此操作无法撤销。",
                    slugs.len()
                ))?
            {
                return Ok(());
            }
            send(
                "/api/posts/batch",
                "POST",
                json!({"action":cmd,"slugs":slugs}),
            )
            .await?;
        }
        "remove" | "approve" | "reject" => {
            let row = b.closest("[data-endpoint]")?.ok_or("找不到记录")?;
            let url = row.get_attribute("data-endpoint").ok_or("找不到记录")?;
            if cmd == "remove" {
                if !win().confirm_with_message("确定删除这条评论？")? {
                    return Ok(());
                }
                send(&url, "DELETE", Value::Null).await?;
            } else {
                let note = row
                    .query_selector("textarea")?
                    .map(|e| e.unchecked_into::<HtmlTextAreaElement>().value());
                send(&url,"PATCH",json!({"action":cmd,"status":if cmd=="approve"{"approved"}else{"rejected"},"admin_note":note})).await?;
            }
        }
        _ => return Ok(()),
    }
    win().location().reload()
}
fn publication_alerts() {
    if find("#learn-reminders").is_none() {
        return;
    }
    const KEY: &str = "learn-alert-cooldown";
    const DAY: f64 = 86_400_000.;
    let now = js_sys::Date::now();
    let storage = win().local_storage().ok().flatten();
    let mut seen = storage
        .as_ref()
        .and_then(|s| s.get_item(KEY).ok().flatten())
        .and_then(|data| serde_json::from_str::<serde_json::Map<String, Value>>(&data).ok())
        .unwrap_or_default();
    seen.retain(|_, v| {
        v.as_f64()
            .is_some_and(|t| (0.0..2.0 * DAY).contains(&(now - t)))
    });
    let mut visible = false;
    for item in elements("#learn-reminders [data-audit-key]") {
        let Some(key) = item.get_attribute("data-audit-key") else {
            continue;
        };
        if seen
            .get(&key)
            .and_then(Value::as_f64)
            .is_some_and(|t| now - t < DAY)
        {
            let _ = item.set_attribute("hidden", "");
        } else {
            visible = true;
            seen.insert(key, json!(now));
        }
    }
    show("#learn-reminders", visible);
    if let Some(s) = storage {
        let _ = s.set_item(KEY, &Value::Object(seen).to_string());
    }
}
pub fn init() -> Result<(), JsValue> {
    publication_alerts();
    if let Some(filter) = find("#archive-filter") {
        let progress: Value = win()
            .local_storage()
            .ok()
            .flatten()
            .and_then(|s| s.get_item("mindstack:learn-progress").ok().flatten())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let records: Vec<_> = progress["records"]
            .as_array()
            .into_iter()
            .flatten()
            .take(100)
            .cloned()
            .collect();
        caption(
            "#archive-completed",
            &records
                .iter()
                .filter(|v| v["state"] == "completed")
                .count()
                .to_string(),
        );
        listen(&filter, "change", move |_| {
            let key = val("#archive-filter");
            for row in elements("[data-archive]") {
                let slug = row.get_attribute("data-archive").unwrap_or_default();
                let matched = records
                    .iter()
                    .any(|v| v["slug"] == slug && v["state"] == key);
                let _ = row.toggle_attribute_with_force("hidden", key != "all" && !matched);
            }
        })?;
    }
    let Some(root) = find("#management, #submission") else {
        return Ok(());
    };
    rich::init()?;
    if let Some(form) = find("#pet-import") {
        listen(&form, "submit", |e| e.prevent_default())?;
        listen(&form, "input", |_| {
            if let Some(b) = find("[data-operation=pet-import]") {
                let _ =
                    b.toggle_attribute_with_force("disabled", val("#pet-url").trim().is_empty());
            }
        })?;
    }
    if find("#admin-editor").is_some() {
        spawn_local(async {
            if let Err(e) = rich::mode("rich").await {
                caption("#admin-message", &e.as_string().unwrap_or_default());
                show("#admin-message", true)
            }
        });
    }
    listen(&root, "change", |_| update())?;
    listen(&root, "input", |e| {
        if target(&e).is_some_and(|t| matches!(t.id().as_str(), "catalog-search" | "image-filter"))
        {
            let query = val("#catalog-search").to_lowercase();
            let filter = val("#image-filter");
            let mut count = 0;
            for row in elements("[data-catalog]") {
                let slug = row.get_attribute("data-image-slug").unwrap_or_default();
                let visible =
                    (filter.is_empty() || filter == slug || filter == "__none" && slug.is_empty())
                        && row
                            .text_content()
                            .unwrap_or_default()
                            .to_lowercase()
                            .contains(&query);
                let _ = row.toggle_attribute_with_force("hidden", !visible);
                count += usize::from(visible);
            }
            caption("#image-count", &count.to_string());
        }
    })?;
    listen(&root, "click", |e| {
        let Some(b) = target(&e).and_then(|e| e.closest("button").ok().flatten()) else {
            return;
        };
        if let Some(k) = b.get_attribute("data-queue") {
            for t in elements("[data-queue]") {
                let _ = t.set_attribute(
                    "aria-pressed",
                    if t.get_attribute("data-queue").as_ref() == Some(&k) {
                        "true"
                    } else {
                        "false"
                    },
                );
            }
            let mut any = false;
            for t in elements("[data-endpoint]") {
                any |= k == "all" || t.get_attribute("data-status").as_ref() == Some(&k);
                let _ = t.toggle_attribute_with_force(
                    "hidden",
                    k != "all" && t.get_attribute("data-status").as_ref() != Some(&k),
                );
            }
            show("#queue-empty", !any);
            caption(
                "#queue-empty p",
                if b.class_list().contains("comment-filter") {
                    match k.as_str() {
                        "pending" => "暂无待审核评论",
                        "approved" => "暂无已通过评论",
                        _ => "暂无已拒绝评论",
                    }
                } else if k == "pending" {
                    "暂无待审核请求"
                } else {
                    "暂无请求"
                },
            );
        } else if let Some(cmd) = b.get_attribute("data-operation") {
            show("#admin-message", false);
            let _ = b.set_attribute("disabled", "");
            spawn_local(async move {
                if let Err(err) = handle(&b, &cmd).await {
                    caption(
                        "#admin-message",
                        &err.as_string()
                            .unwrap_or_else(|| "无法保存，请重试。".into()),
                    );
                    caption("#catalog-error", &err.as_string().unwrap_or_default());
                    show("#admin-message", true)
                }
                let _ = b.remove_attribute("disabled");
            })
        }
    })
}

async fn catalog(b: &Element, cmd: &str) -> Result<(), JsValue> {
    let base = find("#catalog")
        .and_then(|e| e.get_attribute("data-api"))
        .ok_or("页面错误")?;
    let dialog = find("#catalog-modal")
        .ok_or("找不到编辑器")?
        .dyn_into::<HtmlDialogElement>()?;
    let record: Value = b
        .closest("[data-catalog]")?
        .and_then(|e| e.get_attribute("data-catalog"))
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);
    let mut endpoint = if let Some(id) = record["id"].as_i64() {
        if base == "/api/posts/image" {
            format!("{base}?id={id}")
        } else {
            format!("{base}/{id}")
        }
    } else {
        base.clone()
    };
    match cmd {
        "copy-url" => {
            wasm_bindgen_futures::JsFuture::from(
                win()
                    .navigator()
                    .clipboard()
                    .write_text(record["url"].as_str().unwrap_or_default()),
            )
            .await?;
            b.set_text_content(Some("已复制"));
            return Ok(());
        }
        "catalog-remove" => {
            if !win().confirm_with_message("确定删除这条记录？")? {
                return Ok(());
            }
            send(&endpoint, "DELETE", Value::Null).await?;
        }
        "catalog-toggle" => {
            send(
                &endpoint,
                "PATCH",
                json!({"enabled":record["enabled"]!=true}),
            )
            .await?;
        }
        "catalog-cancel" => {
            dialog.close();
            return Ok(());
        }
        "catalog-edit" => {
            caption("#catalog-error", "");
            dialog.set_attribute("data-save", &endpoint)?;
            dialog.set_attribute("data-edit-id", &win().crypto()?.random_uuid())?;
            for e in elements("#catalog-modal [data-media] [role=status]") {
                e.set_text_content(None);
            }
            for e in elements("[data-column]") {
                let k = e.get_attribute("data-column").unwrap_or_default();
                let v = &record[&k];
                let text = match v {
                    Value::Array(a) => a
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(", "),
                    Value::Null => match k.as_str() {
                        "price" | "sort_order" => "0",
                        "rarity" => "common",
                        "render_type" => "gif",
                        _ => "",
                    }
                    .to_owned(),
                    Value::String(s) => s.clone(),
                    _ => v.to_string(),
                };
                e.set_attribute("data-initial", &text)?;
                if let Some(i) = e.dyn_ref::<HtmlInputElement>() {
                    if i.type_() == "checkbox" {
                        i.set_checked(v.as_bool().unwrap_or(k == "enabled"))
                    } else {
                        i.set_value(&text)
                    }
                } else if let Some(a) = e.dyn_ref::<HtmlTextAreaElement>() {
                    a.set_value(&text)
                }
            }
            return dialog.show_modal();
        }
        "catalog-save" => {
            endpoint = dialog.get_attribute("data-save").ok_or("找不到记录")?;
            let create = endpoint == base;
            let mut data = json!({});
            for e in elements("[data-column]") {
                let k = e.get_attribute("data-column").unwrap_or_default();
                let s = val(&format!("[data-column='{k}']"));
                if let Some(i) = e.dyn_ref::<HtmlInputElement>() {
                    if i.type_() == "checkbox" {
                        if create
                            || e.get_attribute("data-initial") != Some(i.checked().to_string())
                        {
                            data[k] = json!(i.checked())
                        }
                        continue;
                    }
                    if !create && e.get_attribute("data-initial") == Some(s.clone()) {
                        continue;
                    }
                    if i.type_() == "number" {
                        if !s.is_empty() {
                            data[k] = serde_json::from_str(&s).map_err(|_| "数字格式有误")?
                        }
                        continue;
                    }
                } else if !create && e.get_attribute("data-initial") == Some(s.clone()) {
                    continue;
                }
                data[&k] = if matches!(k.as_str(), "tags" | "highlights" | "tech_stack") {
                    json!(
                        s.split([',', '，', '\n'])
                            .map(str::trim)
                            .filter(|v| !v.is_empty())
                            .collect::<Vec<_>>()
                    )
                } else {
                    json!(s)
                }
            }
            if !create && data == json!({}) {
                dialog.close();
                return Ok(());
            }
            send(&endpoint, if create { "POST" } else { "PATCH" }, data).await?;
        }
        _ => return Ok(()),
    }
    win().location().reload()
}
async fn pets(b: &Element, cmd: &str) -> Result<(), JsValue> {
    use maud::html;
    match cmd {
        "pet-search" => {
            let page = b
                .get_attribute("data-page")
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(1);
            let q = js_sys::encode_uri_component(&val("#pet-search"))
                .as_string()
                .unwrap_or_default();
            let v = send(
                &format!("/api/admin/shop/pets/browse?page={page}&pageSize=12&search={q}"),
                "GET",
                Value::Null,
            )
            .await?;
            find("#pet-results").ok_or("页面已变化")?.set_inner_html(&html!{
div class="grid grid-cols-2 md:grid-cols-4 gap-2"{@for p in v["pets"].as_array().into_iter().flatten(){
button class="rounded-xl border p-3" data-operation="pet-pick" data-key=(p["id"].as_str().unwrap_or_default()){
@if let Some(url)=p["posterUrl"].as_str().filter(|s|s.starts_with("https://codex-pets.net/assets/pets/")){img class="h-20 m-auto" referrerpolicy="no-referrer" src=(url) alt="";}
(p["displayName"].as_str().unwrap_or_default())
}}}
div.admin-bar{@if page>1{button data-operation="pet-search" data-page=(page-1){"上一页"}}span{(page)" / "(v["totalPages"])}@if v["totalPages"].as_u64().unwrap_or(0)>page as u64{button data-operation="pet-search" data-page=(page+1){"下一页"}}}
}.into_string())
        }
        "pet-pick" => {
            input("#pet-url")
                .ok_or("页面已变化")?
                .set_value(&b.get_attribute("data-key").unwrap_or_default());
            if let Some(b) = find("[data-operation=pet-import]") {
                b.remove_attribute("disabled")?;
            }
        }
        "pet-import" => {
            let key = val("#pet-url");
            let price = val("#pet-price").parse::<u32>().map_err(|_| "请填写价格")?;
            if !key.is_empty() && win().confirm_with_message("导入素材并更新同名商品？")?
            {
                send(
                    "/api/admin/shop/pets/import",
                    "POST",
                    json!({"url":key,"price":price,"rarity":val("#pet-rarity")}),
                )
                .await?;
                win().location().reload()?
            }
        }
        _ => {}
    }
    Ok(())
}
