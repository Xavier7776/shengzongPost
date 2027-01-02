use super::*;
use wasm_bindgen_futures::spawn_local;
fn local(key: &str) -> Option<String> {
    win().local_storage().ok()??.get_item(key).ok()?
}
fn apply() {
    let p: Value = local("arc_prefs")
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    for (name, id) in [("showBookmarks", "bookmarks"), ("showLikes", "likes")] {
        if let Some(i) = input(&format!("#pref-{id}")) {
            i.set_checked(p[name] != false)
        }
    }
    for s in ["like", "dislike"] {
        show(&format!("[data-social={s}]"), p["showLikes"] != false)
    }
    for b in elements("[data-action=bookmark]") {
        let _ = b.toggle_attribute_with_force("hidden", p["showBookmarks"] == false);
    }
}
async fn api(url: &str, method: &str, d: Value) -> Result<Value, JsValue> {
    let r = account::request(url, method, &d, None).await?;
    if r.status() == 401 && method != "GET" {
        go(&format!(
            "/login?callbackUrl={}",
            js_sys::encode_uri_component(&win().location().pathname()?)
        ))
    }
    let v = account::data(&r).await?;
    if !r.ok() {
        return Err(v["error"].as_str().unwrap_or("请求失败，请重试").into());
    }
    Ok(v)
}
async fn action(k: &str, change: bool) -> Result<(), JsValue> {
    match k {
        "follow" => {
            let b = find("[data-social=follow]").ok_or("未找到作者")?;
            let id = b.get_attribute("data-target").ok_or("无效用户")?;
            if !change
                && let Ok(me) = api("/api/auth/session", "GET", Value::Null).await
                && (me["user"]["id"].as_str() == Some(id.as_str())
                    || me["user"]["id"].to_string() == id)
            {
                show("[data-social=follow]", false);
                return Ok(());
            }
            let v = if change {
                api(
                    "/api/follows",
                    "POST",
                    json!({"targetId":id.parse::<i32>().map_err(|_|"用户无效")?}),
                )
                .await?
            } else {
                api(&format!("/api/follows?targetId={id}"), "GET", Value::Null).await?
            };
            for b in elements("[data-social=follow]") {
                let label = b.query_selector("span")?.unwrap_or_else(|| b.clone());
                label.set_text_content(Some(if v["isMutual"] == true {
                    "互相关注"
                } else if v["isFollowing"] == true {
                    "已关注"
                } else {
                    "关注"
                }));
                b.set_attribute(
                    "aria-pressed",
                    if v["isFollowing"] == true {
                        "true"
                    } else {
                        "false"
                    },
                )?;
            }
            if let Some(n) = v["followers"].as_i64() {
                for el in elements("[data-follower-count]") {
                    el.set_text_content(Some(&n.to_string()));
                }
            }
        }
        "like" | "dislike" => {
            let slug = find("#comments")
                .and_then(|e| e.get_attribute("data-article"))
                .ok_or("文章不存在")?;
            let v = if change {
                api("/api/reactions", "POST", json!({"slug":slug,"type":k})).await?
            } else {
                api(
                    &format!(
                        "/api/reactions?slug={}",
                        js_sys::encode_uri_component(&slug)
                    ),
                    "GET",
                    Value::Null,
                )
                .await?
            };
            for t in ["like", "dislike"] {
                if let Some(b) = find(&format!("[data-social={t}]")) {
                    let active = v["userReaction"] == t;
                    b.set_attribute("aria-pressed", if active { "true" } else { "false" })?;
                    if change && t == "like" && active {
                        polish::spark(&b);
                    }
                    if let Some(count) = b.query_selector("span")? {
                        count.set_text_content(Some(&v[format!("{t}s")].to_string()));
                    }
                }
            }
        }
        "code" => {
            let v = api("/api/user/password", "POST", Value::Null).await?;
            caption(
                "#social-status",
                &format!("验证码已发送至 {}", v["email"].as_str().unwrap_or("邮箱")),
            );
            show("#profile-password", true);
            caption("[data-social=code]", "重新发送验证码");
        }
        "change" => {
            let get = |s| input(s).map(|i| i.value()).unwrap_or_default();
            let pw = get("#pw-next");
            if pw != get("#pw-confirm") {
                return Err("两次输入的密码不一致".into());
            }
            api(
                "/api/user/password",
                "PATCH",
                json!({"code":get("#pw-token"),"newPassword":pw}),
            )
            .await?;
            caption("#social-status", "密码已修改，请重新登录。");
            show("#profile-password", false);
            go("/login");
        }
        _ => {}
    }
    Ok(())
}
fn run(k: String, change: bool) {
    let sel = match k.as_str() {
        "like" | "dislike" => "[data-social=like],[data-social=dislike]",
        "follow" => "[data-social=follow]",
        _ => "[data-social=code],#profile-password button",
    };
    let buttons = elements(sel);
    if buttons.iter().any(|b| b.has_attribute("disabled")) {
        return;
    }
    for b in &buttons {
        let _ = b.set_attribute("disabled", "");
    }
    spawn_local(async move {
        if let Err(e) = action(&k, change).await
            && change
        {
            caption(
                "#social-status",
                &e.as_string().unwrap_or_else(|| "网络异常，请重试".into()),
            )
        }
        for b in buttons {
            let _ = b.remove_attribute("disabled");
        }
    });
}
fn refresh_points(uid: String) {
    spawn_local(async move {
        if let Ok(v) = api(&format!("/api/points?userId={uid}"), "GET", Value::Null).await
            && let Some(n) = v["points"].as_i64()
        {
            for el in elements("[data-profile-score]") {
                el.set_text_content(Some(&n.to_string()));
            }
        }
    })
}
pub fn init() -> Result<(), JsValue> {
    if let Some(uid) = find("#profile-points").and_then(|el| el.get_attribute("data-user")) {
        refresh_points(uid.clone());
        listen(&doc(), "visibilitychange", move |_| {
            if !doc().hidden() {
                refresh_points(uid.clone());
            }
        })?;
    }
    for button in elements("[data-expand-list]") {
        listen(&button.clone(), "click", move |_| {
            let expand = button.get_attribute("aria-expanded").as_deref() != Some("true");
            for list in elements("[data-public-list]") {
                let _ = list.toggle_attribute_with_force("data-collapsed", !expand);
            }
            for b in elements("[data-expand-list]") {
                let _ = b.set_attribute("aria-expanded", if expand { "true" } else { "false" });
                if let Ok(Some(span)) = b.query_selector("span") {
                    let label = b.get_attribute("data-label").unwrap_or_default();
                    span.set_text_content(Some(if expand { "收起" } else { &label }));
                }
            }
        })?;
    }
    for list in elements("[data-own-history]") {
        let recent: Vec<Value> = local("arc_reading_history")
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if !recent.is_empty() {
            list.set_text_content(None);
        }
        for item in recent.iter().take(20) {
            if let (Some(slug), Some(title)) = (item["slug"].as_str(), item["title"].as_str()) {
                let a = doc().create_element("a")?;
                a.set_class_name("block p-4 border rounded-xl");
                a.set_attribute(
                    "href",
                    &format!("/blog/{}", js_sys::encode_uri_component(slug)),
                )?;
                a.set_text_content(Some(&format!(
                    "{}　{}",
                    title,
                    item["readAt"]
                        .as_str()
                        .and_then(|d| d.get(..10))
                        .unwrap_or_default()
                )));
                list.append_child(&a)?;
            }
        }
    }
    if find("[data-social]").is_none() {
        return Ok(());
    }
    apply();
    listen(&win(), "storage", |_| apply())?;
    for i in elements("#pref-likes,#pref-bookmarks") {
        listen(&i, "change", |_| {
            let next = json!({"showLikes":input("#pref-likes").is_some_and(|i|i.checked()),"showBookmarks":input("#pref-bookmarks").is_some_and(|i|i.checked())});
            if let Ok(Some(s)) = win().local_storage() {
                let _ = s.set_item("arc_prefs", &next.to_string());
            }
        })?
    }
    for k in ["follow", "like"] {
        if find(&format!("[data-social={k}]")).is_some() {
            run(k.into(), false)
        }
    }
    if let Some(form) = find("#profile-password") {
        listen(&form, "submit", |e| {
            e.prevent_default();
            run("change".into(), true)
        })?;
    }
    listen(&doc(), "click", |e| {
        if let Some(k) = target(&e)
            .and_then(|b| b.closest("[data-social]").ok().flatten())
            .and_then(|b| b.get_attribute("data-social"))
        {
            run(k, true)
        }
    })
}
