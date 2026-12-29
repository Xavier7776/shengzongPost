use super::*;
use wasm_bindgen_futures::spawn_local;
use web_sys::{FormData, HtmlFormElement};

async fn send(
    path: &str,
    method: &str,
    data: &Value,
    owner: Option<&str>,
) -> Result<Value, JsValue> {
    let r = account::request(path, method, data, owner).await?;
    let v = account::data(&r).await?;
    if !r.ok() {
        return Err(v["error"].as_str().unwrap_or("操作失败，请重试。").into());
    }
    Ok(v)
}
fn tokens(s: &str) -> Value {
    json!(
        s.split([',', '，'])
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
    )
}
async fn submit(f: &HtmlFormElement) -> Result<&'static str, JsValue> {
    if f.query_selector("[data-asset]:disabled")?.is_some() {
        return Err("正在上传文件，请稍后提交。".into());
    }
    let form = FormData::new_with_form(f)?;
    let v = |s: &str| form.get(s).as_string().unwrap_or_default();
    let owner = f.get_attribute("data-actor");
    match f.id().as_str() {
        "submission" => {
            if v("content").trim().is_empty() {
                return Err("请填写正文".into());
            }
            let slug = v("slug");
            let mut data = json!({
 "post_slug":if f.get_attribute("data-new").as_deref()==Some("true"){format!("__new__:{}",slug.trim())}else{slug},
 "title":v("title"),"content":v("content"),"excerpt":v("excerpt"),"tags":tokens(&v("tags")),
 "from_id":f.get_attribute("data-from").and_then(|s|s.parse::<i32>().ok())});
            if !v("cover_image").trim().is_empty() {
                data["cover_image"] = json!(v("cover_image"))
            }
            send("/api/edit-requests", "POST", &data, owner.as_deref()).await?;
            go("/dashboard");
            Ok("已提交审核")
        }
        "settings" => {
            let mut data = json!({"tech_stack":tokens(&v("tech_stack"))});
            for k in [
                "name",
                "avatar",
                "title",
                "phone",
                "location",
                "bio",
                "motto",
                "website",
                "github_url",
                "twitter_url",
            ] {
                let value = v(k);
                if !value.trim().is_empty() {
                    data[k] = json!(value.trim())
                }
            }
            send("/api/user/profile", "PATCH", &data, owner.as_deref()).await?;
            Ok("资料已保存")
        }
        "contact-form" => {
            send(
                "/api/contact",
                "POST",
                &json!({"name":v("name"),"email":v("email"),"message":v("message")}),
                None,
            )
            .await?;
            f.reset();
            Ok("消息已发送")
        }
        "comment" => {
            let slug = find("#comments")
                .and_then(|e| e.get_attribute("data-article"))
                .ok_or("文章已变更")?;
            send(
                "/api/comments",
                "POST",
                &json!({"post_slug":slug,"content":v("content"),"parent_id":f.get_attribute("data-parent").and_then(|id|id.parse::<i64>().ok())}),
                owner.as_deref(),
            )
            .await?;
            f.reset();
            Ok("评论已提交，等待管理员审核，通过后将显示")
        }
        _ => Err("操作失败".into()),
    }
}
fn sharing() -> Result<(), JsValue> {
    if let Some(dialog) = find("#share-code") {
        listen(&dialog, "click", move |e| {
            if target(&e).is_some_and(|el| {
                el.id() == "share-code" || el.closest("[data-close-share]").ok().flatten().is_some()
            }) {
                show("#share-code", false)
            }
        })?;
        listen(&doc(), "keydown", |e| {
            if e.dyn_ref::<web_sys::KeyboardEvent>()
                .is_some_and(|k| k.key() == "Escape")
            {
                show("#share-code", false)
            }
        })?;
    }
    for b in elements("[data-share]") {
        listen(&b.clone(), "click", move |_| {
            let Ok(url) = win()
                .location()
                .origin()
                .and_then(|origin| win().location().pathname().map(|p| origin + &p))
            else {
                return;
            };
            match b.get_attribute("data-share").as_deref() {
                Some("copy") => {
                    let promise = win().navigator().clipboard().write_text(&url);
                    let button = b.clone();
                    spawn_local(async move {
                        if wasm_bindgen_futures::JsFuture::from(promise).await.is_ok() {
                            let _ = button.set_attribute("data-copied", "");
                            caption("[data-share=copy] span", "已复制");
                            let end = Closure::once_into_js(move || {
                                let _ = button.remove_attribute("data-copied");
                                caption("[data-share=copy] span", "复制链接");
                            });
                            let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(
                                end.unchecked_ref(),
                                2000,
                            );
                        }
                    });
                }
                Some("wechat") => {
                    let Ok(qr) = qrcodegen::QrCode::encode_text(&url, qrcodegen::QrCodeEcc::Low)
                    else {
                        return;
                    };
                    let width = qr.size();
                    let mut path = String::new();
                    for y in 0..width {
                        let mut x = 0;
                        while x < width {
                            if !qr.get_module(x, y) {
                                x += 1;
                                continue;
                            }
                            let start = x;
                            while x < width && qr.get_module(x, y) {
                                x += 1;
                            }
                            path.push_str(&format!("M{start},{y}h{}v1H{start}z", x - start));
                        }
                    }
                    if let Some(svg) = find("#share-code svg[data-qr]") {
                        let _ = svg.set_attribute("viewBox", &format!("0 0 {width} {width}"));
                        if let Ok(Some(p)) = svg.query_selector("path") {
                            let _ = p.set_attribute("d", &path);
                        }
                    }
                    show("#share-code", true);
                }
                Some(network @ ("weibo" | "twitter")) => {
                    let title = find("[data-post]")
                        .and_then(|e| e.get_attribute("data-title"))
                        .unwrap_or_default();
                    let url = js_sys::encode_uri_component(&url);
                    let title = js_sys::encode_uri_component(&title);
                    let href = if network == "weibo" {
                        format!("https://service.weibo.com/share/share.php?url={url}&title={title}")
                    } else {
                        format!("https://twitter.com/intent/tweet?url={url}&text={title}")
                    };
                    let _ = win().open_with_url_and_target_and_features(
                        &href,
                        "_blank",
                        "width=600,height=500,noopener",
                    );
                }
                _ => {}
            }
        })?;
    }
    Ok(())
}

fn update_tags(mut tags: Vec<String>) -> Result<(), JsValue> {
    tags.retain(|s| !s.trim().is_empty());
    let Some(parent) = find("#stack-tags") else {
        return Ok(());
    };
    if let Some(v) = input("#stack-value") {
        v.set_value(&tags.join(", "))
    }
    caption("#stack-count", &format!("{}/30", tags.len()));
    show("#stack-tags", !tags.is_empty());
    parent.set_text_content(None);
    for (i, tag) in tags.iter().enumerate() {
        let b = doc().create_element("button")?;
        b.set_attribute("type", "button")?;
        b.set_attribute("data-remove-tag", &i.to_string())?;
        b.set_class_name("px-3 py-1 rounded-lg bg-indigo-50 text-indigo-600 text-xs font-semibold");
        b.set_text_content(Some(&format!("{tag} ×")));
        parent.append_child(&b)?;
    }
    Ok(())
}
fn current_tags() -> Vec<String> {
    let data = input("#stack-value").map(|e| e.value()).unwrap_or_default();
    data.split([',', '，'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}
fn add_tags() {
    if let Some(el) = input("#stack-input") {
        let mut tags = current_tags();
        for tag in el
            .value()
            .split([',', '，'])
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            if tags.len() < 30 && !tags.iter().any(|v| v == tag) {
                tags.push(tag.to_string())
            }
        }
        let _ = update_tags(tags);
        el.set_value("");
    }
}
fn settings() -> Result<(), JsValue> {
    if find("#settings").is_none() {
        return Ok(());
    }
    update_tags(current_tags())?;
    if let Some(el) = find("#stack-input") {
        listen(&el, "keydown", |e| {
            if e.dyn_ref::<web_sys::KeyboardEvent>()
                .is_some_and(|k| k.key() == "Enter" && !k.is_composing())
            {
                e.prevent_default();
                add_tags();
            }
        })?;
    }
    if let Some(el) = find("#settings-bio") {
        listen(&el, "input", |e| {
            if let Some(t) =
                target(&e).and_then(|e| e.dyn_into::<web_sys::HtmlTextAreaElement>().ok())
            {
                caption(
                    "#bio-count",
                    &format!("{}/200", t.value().encode_utf16().count()),
                );
            }
        })?;
    }
    listen(&doc(), "click", |e| {
        let Some(button) = target(&e).and_then(|el| el.closest("button").ok().flatten()) else {
            return;
        };
        if button.id() == "stack-add" {
            add_tags();
        }
        if let Some(i) = button
            .get_attribute("data-remove-tag")
            .and_then(|s| s.parse::<usize>().ok())
        {
            let mut tags = current_tags();
            if i < tags.len() {
                tags.remove(i);
                let _ = update_tags(tags);
            }
        }
        let menu = find("[data-settings-tab]").and_then(|t| t.closest("aside").ok().flatten());
        if button.has_attribute("data-settings-menu") {
            if let Some(menu) = menu {
                let _ = menu.class_list().toggle("hidden");
            }
            return;
        }
        if let Some(tab) = button.get_attribute("data-settings-tab") {
            if let Some(menu) = menu {
                let _ = menu.class_list().add_1("hidden");
            }
            for panel in elements("[data-settings-page]") {
                let _ = panel.toggle_attribute_with_force(
                    "hidden",
                    panel.get_attribute("data-settings-page") != Some(tab.clone()),
                );
            }
            for btn in elements("[data-settings-tab]") {
                let on = btn.get_attribute("data-settings-tab") == Some(tab.clone());
                btn.set_class_name(
                    &btn.get_attribute(if on { "data-on" } else { "data-off" })
                        .unwrap_or_default(),
                );
                let _ = btn.set_attribute("aria-pressed", if on { "true" } else { "false" });
                if let Ok(Some(dot)) = btn.query_selector("div") {
                    let _ = dot.toggle_attribute_with_force("hidden", !on);
                }
            }
            caption(
                "#settings-heading",
                button.text_content().unwrap_or_default().trim(),
            );
            show("#settings-save", tab == "account");
            win().scroll_to_with_x_and_y(0., 0.);
        }
    })
}
pub fn init() -> Result<(), JsValue> {
    settings()?;
    if let Some(search) = input("#author-search") {
        listen(&search.clone(), "input", move |_| {
            let query = search.value().trim().to_lowercase();
            let mut any = false;
            for item in elements("[data-author-post]") {
                let visible = item
                    .get_attribute("data-author-post")
                    .unwrap_or_default()
                    .to_lowercase()
                    .contains(&query);
                any |= visible;
                let _ = item.class_list().toggle_with_force("hidden", !visible);
            }
            show("#author-empty", !any);
        })?;
    }
    sharing()?;
    for form in elements("#settings,#submission,#contact-form,#comment") {
        let f = form.clone().dyn_into::<HtmlFormElement>()?;
        listen(&form, "submit", move |e| {
            e.prevent_default();
            let form = f.clone();
            let Some(button) = form
                .query_selector("button[type=submit]")
                .ok()
                .flatten()
                .or_else(|| find("#settings-save"))
            else {
                return;
            };
            if button.has_attribute("disabled") {
                return;
            }
            let _ = button.set_attribute("disabled", "");
            spawn_local(async move {
                let result = submit(&form).await;
                if let Ok(Some(el)) = form.query_selector(if form.id() == "settings" {
                    "#settings-result"
                } else {
                    "[role=status],[role=alert]"
                }) {
                    let text = match result {
                        Ok(msg) => msg.into(),
                        Err(e) => e.as_string().unwrap_or_else(|| "无法提交，请重试。".into()),
                    };
                    el.set_text_content(Some(&text));
                }
                let _ = button.remove_attribute("disabled");
            })
        })?
    }
    if let Some(section) = find("#comments[data-article]") {
        let slug = section.get_attribute("data-article").unwrap_or_default();
        spawn_local(async move {
            if let Ok(session) = send("/api/auth/session", "GET", &Value::Null, None).await
                && let Some(id) = session["user"]["id"].as_str()
            {
                if let Some(form) = find("#comment") {
                    let _ = form.set_attribute("data-actor", id);
                }
                show("#comment-login", false);
                show("#comment", true);
            }
            let _ = send("/api/posts/view", "POST", &json!({"slug":slug}), None).await;
        });
        listen(&section, "click", |e| {
            if let Some(reply) = target(&e).and_then(|e| e.closest("[data-reply]").ok().flatten())
                && let Some(form) = find("#comment")
            {
                if !form.has_attribute("data-actor") {
                    go("/login");
                    return;
                }
                let id = reply.get_attribute("data-reply").unwrap_or_default();
                let _ = form.set_attribute("data-parent", &id);
                show("#comment [data-reply]", !id.is_empty());
                if let Some(input) = find("#comment textarea")
                    .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
                {
                    let _ = input.focus();
                }
            }
            let Some(b) = target(&e).and_then(|e| e.closest("[data-comment-like]").ok().flatten())
            else {
                return;
            };
            let Some(id) = b
                .get_attribute("data-comment-like")
                .and_then(|s| s.parse::<i32>().ok())
            else {
                return;
            };
            let Some(actor) = find("#comment").and_then(|f| f.get_attribute("data-actor")) else {
                go("/login");
                return;
            };
            let _ = b.set_attribute("disabled", "");
            spawn_local(async move {
                match send(
                    "/api/comments",
                    "PATCH",
                    &json!({"commentId":id}),
                    Some(&actor),
                )
                .await
                {
                    Ok(v) => {
                        let _ = b.set_attribute(
                            "aria-pressed",
                            if v["liked"] == true { "true" } else { "false" },
                        );
                        b.set_text_content(Some(&format!("赞 · {}", v["count"])))
                    }
                    Err(_) => caption("#comment [role=status]", "点赞失败，请重试。"),
                }
                let _ = b.remove_attribute("disabled");
            })
        })?
    }
    Ok(())
}
