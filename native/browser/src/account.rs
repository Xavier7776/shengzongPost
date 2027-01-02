use super::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    DomParser, FormData, Headers, HtmlFormElement, RequestInit, Response, SupportedType,
};

pub(super) async fn request(
    url: &str,
    method: &str,
    body: &Value,
    owner: Option<&str>,
) -> Result<Response, JsValue> {
    let init = RequestInit::new();
    init.set_method(method);
    let headers = Headers::new()?;
    if let Some(id) = owner {
        headers.set("x-account-id", id)?;
    }
    if !body.is_null() {
        headers.set("Content-Type", "application/json")?;
        init.set_body(&body.to_string().into());
    }
    init.set_headers(&headers);
    JsFuture::from(win().fetch_with_str_and_init(url, &init))
        .await?
        .dyn_into()
}
pub(super) async fn data(r: &Response) -> Result<Value, JsValue> {
    let text = JsFuture::from(r.text()?).await?.as_string().ok_or("data")?;
    serde_json::from_str(&text).map_err(|_| JsValue::from_str("invalid response"))
}
fn error(f: &Element, s: &str) {
    if let Ok(Some(el)) = f.query_selector("[role=alert]") {
        el.set_text_content(Some(s));
        let _ = el.toggle_attribute_with_force("hidden", s.is_empty());
    }
    if !s.is_empty() {
        polish::shake(f);
    }
}
fn reset(step: &str) {
    for name in ["send-code", "change-password", "changed"] {
        show(&format!("#{name}"), name == step);
    }
}
fn submit(f: HtmlFormElement) {
    let form = match FormData::new_with_form(&f) {
        Ok(form) => form,
        Err(_) => return,
    };
    let get = |key: &str| form.get(key).as_string().unwrap_or_default();
    let email = get("email");
    let password = get("password");
    let (path, method, payload) = match f.id().as_str() {
        "login" => (
            "/api/auth/callback/credentials",
            "POST",
            json!({"email":email,"password":password}),
        ),
        "register" => {
            if password != get("confirm") {
                return error(&f, "两次输入的密码不一致");
            }
            (
                "/api/auth/register",
                "POST",
                json!({"name":get("name"),"email":email,"password":password}),
            )
        }
        "send-code" => ("/api/user/forgot-password", "POST", json!({"email":email})),
        "change-password" => {
            if get("newPassword") != get("confirm") {
                return error(&f, "两次输入的密码不一致");
            }
            (
                "/api/user/forgot-password",
                "PATCH",
                json!({"email":input("#reset-email").map(|el|el.value()),"code":get("code"),"newPassword":get("newPassword")}),
            )
        }
        _ => return,
    };
    let Ok(Some(button)) = f.query_selector("button:not([type=button])") else {
        return;
    };
    if button.has_attribute("disabled") {
        return;
    }
    let _ = button.set_attribute("disabled", "");
    show(&format!("#{} button[type=submit] span", f.id()), true);
    error(&f, "");
    spawn_local(async move {
        let result = async {
            let reply = request(path, method, &payload, None).await?;
            let result = data(&reply).await?;
            if !reply.ok() {
                error(
                    &f,
                    if f.id() == "login" && reply.status() == 401 {
                        "邮箱或密码错误，或邮箱尚未验证"
                    } else {
                        result["error"].as_str().unwrap_or("操作失败，请重试")
                    },
                );
            } else {
                match f.id().as_str() {
                    "login" => go(&f.get_attribute("data-next").unwrap_or_else(|| "/".into())),
                    "register" => {
                        caption("#address", &email);
                        show("#account-form", false);
                        show("#registered", true)
                    }
                    "send-code" => {
                        caption("#masked", result["email"].as_str().unwrap_or_default());
                        reset("change-password");
                    }
                    _ => reset("changed"),
                }
            }
            Ok::<_, JsValue>(())
        }
        .await;
        if result.is_err() {
            error(&f, "网络错误，请重试")
        }
        let _ = button.remove_attribute("disabled");
        show(&format!("#{} button[type=submit] span", f.id()), false);
    })
}
fn auth_click(el: &Element) {
    if let Some(id) = el.get_attribute("data-eye")
        && let Some(field) = input(&format!("#{id}"))
    {
        let reveal = field.type_() == "password";
        field.set_type(if reveal { "text" } else { "password" });
        let _ = el.set_attribute(
            "aria-label",
            if reveal {
                "隐藏密码"
            } else {
                "显示密码"
            },
        );
        show(&format!("[data-eye={id}]>svg"), !reveal);
        show(&format!("[data-eye={id}]>span"), reveal);
    }
    if let Some(d) = find("#forgot").and_then(|d| d.dyn_into::<HtmlDialogElement>().ok()) {
        if el.id() == "open-reset" {
            reset("send-code");
            for f in elements("#forgot form") {
                error(&f, "");
                f.unchecked_into::<HtmlFormElement>().reset();
            }
            let _ = d.show();
        }
        if el.id() == "resend" {
            reset("send-code")
        }
        if el.has_attribute("data-close-reset") {
            d.close()
        }
    }
}
pub fn bookmark(button: Element, toggle: bool) {
    if button.has_attribute("disabled") {
        return;
    }
    let Some(slug) = button.get_attribute("data-slug") else {
        return;
    };
    let _ = button.set_attribute("disabled", "");
    spawn_local(async move {
        let result = async {
            let r = if toggle {
                request("/api/bookmarks", "POST", &json!({"slug":slug}), None).await?
            } else {
                request(
                    &format!(
                        "/api/bookmarks?slug={}",
                        js_sys::encode_uri_component(&slug)
                    ),
                    "GET",
                    &Value::Null,
                    None,
                )
                .await?
            };
            if !r.ok() {
                if toggle && matches!(r.status(), 401 | 503) {
                    go(&format!(
                        "/login?callbackUrl={}",
                        js_sys::encode_uri_component(&win().location().pathname()?)
                    ))
                }
                return Ok::<_, JsValue>(());
            }
            let on = data(&r).await?["bookmarked"] == true;
            let title = if on { "取消收藏" } else { "收藏文章" };
            if toggle && on {
                polish::spark(&button);
            }
            for b in elements("[data-action=bookmark]") {
                b.class_list().toggle_with_force("is-bookmarked", on)?;
                b.set_attribute("aria-pressed", if on { "true" } else { "false" })?;
                b.set_attribute("aria-label", title)?;
                b.set_attribute("title", title)?;
                if let Some(s) = b.query_selector("span")? {
                    s.set_text_content(Some(if on { "已收藏" } else { "收藏" }));
                }
            }
            Ok(())
        }
        .await;
        if result.is_err() && toggle {
            let _ = button.set_attribute("title", "收藏失败，请重试");
        }
        let _ = button.remove_attribute("disabled");
    });
}
fn notify(root: Element, el: Element) {
    if root.has_attribute("aria-busy") {
        return;
    }
    let Some(id) = el.get_attribute("data-action") else {
        return;
    };
    let Some(owner) = root.get_attribute("data-owner") else {
        return;
    };
    let page = root
        .get_attribute("data-page")
        .and_then(|p| p.parse::<u32>().ok())
        .unwrap_or(1);
    let _ = root.set_attribute("aria-busy", "true");
    spawn_local(async move {
        let result = async {
            if id != "more" {
                let action = mindstack::dispatch("notifications.action", &json!({"id":id}))
                    .map_err(JsValue::from_str)?;
                let r = request(
                    action["url"].as_str().ok_or("url")?,
                    "POST",
                    &action["body"],
                    Some(&owner),
                )
                .await?;
                if !r.ok() {
                    return Err(JsValue::from_str("read"));
                }
                if let Some(a) = el.closest("a")?
                    && let Some(href) = a.get_attribute("href")
                    && href.starts_with('/')
                {
                    go(&href);
                    return Ok(());
                }
            }
            let pages = if id == "more" {
                page.saturating_add(1)
            } else {
                page
            };
            let r = request(
                &format!("/notifications?page={pages}"),
                "GET",
                &Value::Null,
                Some(&owner),
            )
            .await?;
            if !r.ok() || r.redirected() {
                return Err("session".into());
            }
            let text = JsFuture::from(r.text()?).await?.as_string().ok_or("html")?;
            let next = DomParser::new()?
                .parse_from_string(&text, SupportedType::TextHtml)?
                .get_element_by_id("notifications")
                .ok_or("missing")?;
            if next.get_attribute("data-owner").as_ref() != Some(&owner) {
                return Err("owner".into());
            }
            root.replace_with_with_node_1(&next)?;
            Ok::<_, JsValue>(())
        }
        .await;
        let _ = root.remove_attribute("aria-busy");
        if result.is_err() {
            let _ = win().location().reload();
        }
    });
}
pub fn init() -> Result<(), JsValue> {
    if find("#bar").is_some() {
        spawn_local(async {
            let _ = menu().await;
        });
    }
    if let Some(root) = find("#account") {
        listen(&root, "submit", |e| {
            e.prevent_default();
            if let Some(f) = target(&e).and_then(|e| e.dyn_into().ok()) {
                submit(f)
            }
        })?;
        listen(&root, "click", |e| {
            if let Some(b) = target(&e).and_then(|el| el.closest("button").ok().flatten()) {
                auth_click(&b)
            }
        })?;
    }
    if find("#notifications").is_some() {
        listen(&doc(), "click", |e| {
            if let Some(b) =
                target(&e).and_then(|el| el.closest("#notifications [data-action]").ok().flatten())
                && let Some(root) = find("#notifications")
            {
                if let Some(a) = b.closest("a").ok().flatten()
                    && a.get_attribute("href")
                        .is_some_and(|url| url.starts_with('/'))
                {
                    e.prevent_default()
                }
                notify(root, b)
            }
        })?;
    }
    Ok(())
}

fn refresh_bell() {
    spawn_local(async {
        let Ok(r) = request("/api/notifications/unread-count", "GET", &Value::Null, None).await
        else {
            return;
        };
        let Ok(count) = data(&r).await else { return };
        let unread = count["count"].as_u64().unwrap_or_default();
        let text = if unread > 99 {
            "99+".to_string()
        } else {
            unread.to_string()
        };
        for badge in elements("[data-bell] span") {
            badge.set_text_content(Some(&text));
            let _ = badge.toggle_attribute_with_force("hidden", unread == 0);
        }
    })
}
fn toggle_account(b: &Element, open: bool) {
    let _ = b.set_attribute("aria-expanded", if open { "true" } else { "false" });
    if let Some(d) = b.next_element_sibling() {
        let _ = d.toggle_attribute_with_force("hidden", !open);
    }
    if let Ok(Some(arrow)) = b.query_selector(".lucide-chevron-down") {
        let _ = arrow.class_list().toggle_with_force("rotate-180", open);
    }
}
async fn menu() -> Result<(), JsValue> {
    let response = request("/account-menu", "GET", &Value::Null, None).await?;
    if response.status() != 200 {
        return Ok(());
    }
    if let Some(b) = find("[data-action=bookmark]") {
        bookmark(b, false)
    }
    let html = JsFuture::from(response.text()?)
        .await?
        .as_string()
        .ok_or("menu")?;
    let fragment = DomParser::new()?.parse_from_string(&html, SupportedType::TextHtml)?;
    let part = |selector: &str| {
        fragment
            .query_selector(selector)?
            .ok_or(JsValue::from_str("account menu"))
    };
    let menu = part("[data-menu]")?;
    shop::load_cursor(&menu)?;
    let bell = part("[data-bell]")?;
    if let Some(search) = find("#bar a[href='/search']") {
        search.before_with_node_1(&bell.clone_node_with_deep(true)?)?;
    }
    if let Some(a) = find("[data-mobile-login]") {
        a.before_with_node_1(&bell)?;
        let mobile = part("[data-mobile-user]")?;
        a.replace_with_with_node_1(&mobile)?;
    }
    if let Some(a) = find("[data-desktop-login]") {
        if menu.has_attribute("data-admin") {
            if let Some(group) = a.parent_element() {
                group
                    .class_list()
                    .remove_3("md:absolute", "md:left-1/2", "md:-translate-x-1/2")?;
                for (before, after) in [
                    ("space-x-5", "space-x-3"),
                    ("lg:space-x-8", "lg:space-x-5"),
                    ("xl:space-x-10", "xl:space-x-8"),
                ] {
                    group.class_list().replace(before, after)?;
                }
            }
            for link in elements("#bar a[href='/notes'],#drawer a[href='/notes']") {
                link.set_attribute("href", "/study")?;
                link.query_selector("span.capitalize")?
                    .unwrap_or_else(|| link.clone())
                    .set_text_content(Some("学习"));
                if win().location().pathname()?.starts_with("/study/")
                    && link.closest("#bar")?.is_some()
                {
                    link.class_list()
                        .remove_2("text-gray-600", "hover:text-gray-900")?;
                    link.class_list().add_1("text-gray-900")?;
                    link.insert_adjacent_html("beforeend",r#"<span class="absolute bottom-0 left-0 right-0 h-0.5 bg-blue-600 rounded-full"></span>"#)?;
                }
            }
        }
        a.replace_with_with_node_1(&menu)?;
    }
    if let Some(a) = find("#drawer a[href='/login']") {
        let logout = part("[data-mobile-logout]")?;
        a.replace_with_with_node_1(&logout)?;
        if let Some(search) = find("#drawer a[href='/search']") {
            let user = part("[data-drawer-user]")?;
            search.after_with_node_1(&user)?;
        }
    }
    if win().location().pathname()? != "/notifications" {
        refresh_bell();
        let tick = Closure::<dyn Fn()>::new(refresh_bell);
        win().set_interval_with_callback_and_timeout_and_arguments_0(
            tick.as_ref().unchecked_ref(),
            60_000,
        )?;
        tick.forget();
    }
    listen(&doc(), "mousedown", |e| {
        if let Some(el) = target(&e)
            && el.closest("[data-menu]").ok().flatten().is_none()
            && let Some(b) = find("[data-toggle-menu][aria-expanded=true]")
        {
            toggle_account(&b, false);
        }
    })?;
    listen(&doc(), "click", |e| {
        let Some(el) = target(&e) else { return };
        if el.closest("[data-logout]").ok().flatten().is_some() {
            navigation::close();
            spawn_local(async {
                if request("/api/auth/signout", "POST", &Value::Null, None)
                    .await
                    .is_ok_and(|r| r.ok())
                {
                    go("/")
                }
            })
        }
        let selected = el.closest("[data-toggle-menu]").ok().flatten();
        for b in elements("[data-toggle-menu]") {
            let open = selected.as_ref() == Some(&b)
                && b.get_attribute("aria-expanded").as_deref() != Some("true");
            toggle_account(&b, open);
        }
    })
}
