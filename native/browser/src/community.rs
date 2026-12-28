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
        "contact" => {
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
                &json!({"post_slug":slug,"content":v("content")}),
                owner.as_deref(),
            )
            .await?;
            f.reset();
            Ok("评论已提交，等待管理员审核，通过后将显示")
        }
        _ => Err("操作失败".into()),
    }
}
pub fn init() -> Result<(), JsValue> {
    for form in elements("#settings,#submission,#contact,#comment") {
        let f = form.clone().dyn_into::<HtmlFormElement>()?;
        listen(&form, "submit", move |e| {
            e.prevent_default();
            let form = f.clone();
            let Some(button) = form.query_selector("button[type=submit]").ok().flatten() else {
                return;
            };
            if button.has_attribute("disabled") {
                return;
            }
            let _ = button.set_attribute("disabled", "");
            spawn_local(async move {
                let result = submit(&form).await;
                if let Ok(Some(el)) = form.query_selector("[role=status],[role=alert]") {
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
