use super::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{DomParser, Response, SupportedType, Url};

const KEY: &str = "mindstack:search-history";
thread_local! {
    static REQUEST:Cell<u64>=const{Cell::new(0)};
    static TIMER:Cell<Option<i32>>=const{Cell::new(None)};
    static DEBOUNCE:Closure<dyn Fn()>=Closure::new(||navigate(None,None,"1",true));
}

fn recent() -> Vec<String> {
    win()
        .local_storage()
        .ok()
        .flatten()
        .and_then(|s| s.get_item(KEY).ok().flatten())
        .and_then(|v| serde_json::from_str::<Vec<String>>(&v).ok())
        .unwrap_or_default()
}
fn save(terms: &[String]) {
    if let Ok(Some(s)) = win().local_storage() {
        let _ = s.set_item(KEY, &json!(terms).to_string());
    }
}
fn remember(term: &str) {
    if term.is_empty() {
        return;
    }
    let mut terms = recent();
    terms.retain(|s| s != term);
    terms.insert(0, term.to_owned());
    terms.truncate(10);
    save(&terms);
}
fn history() -> Result<(), JsValue> {
    let Some(list) = find("#recent") else {
        return Ok(());
    };
    let terms = recent();
    list.set_text_content(None);
    show(
        "#history",
        !terms.is_empty() && input("#q").is_some_and(|i| i.value().trim().is_empty()),
    );
    for (i, s) in terms.iter().take(10).enumerate() {
        let li = doc().create_element("li")?;
        li.set_class_name(
            "flex items-center justify-between px-4 py-2.5 hover:bg-gray-50 cursor-pointer group",
        );
        let select = doc().create_element("button")?;
        select.set_attribute("type", "button")?;
        select.set_class_name(
            "flex flex-1 min-w-0 items-center gap-2 text-sm text-gray-700 text-left",
        );
        select.set_attribute("data-action", "recent")?;
        select.set_text_content(Some(s));
        let delete = doc().create_element("button")?;
        delete.set_attribute("type", "button")?;
        delete.set_attribute("data-action", "delete")?;
        delete.set_attribute("data-pos", &i.to_string())?;
        delete.set_attribute("aria-label", &format!("删除 {s}"))?;
        delete.set_class_name("flex-shrink-0 w-6 h-6 flex items-center justify-center rounded-full text-gray-300 hover:text-red-500 hover:bg-red-50 opacity-0 group-hover:opacity-100 focus:opacity-100 transition-all");
        delete.set_text_content(Some("×"));
        li.append_child(&select)?;
        li.append_child(&delete)?;
        list.append_child(&li)?;
    }
    Ok(())
}
fn cancel() {
    if let Some(id) = TIMER.take() {
        win().clear_timeout_with_handle(id)
    }
    REQUEST.set(REQUEST.get().wrapping_add(1));
}
async fn load(path: &str, seq: u64) -> Result<(), JsValue> {
    let response: Response = JsFuture::from(win().fetch_with_str(path))
        .await?
        .dyn_into()?;
    if !response.ok() || response.redirected() {
        return Err(JsValue::NULL);
    }
    let html = JsFuture::from(response.text()?)
        .await?
        .as_string()
        .ok_or(JsValue::NULL)?;
    if REQUEST.get() != seq {
        return Ok(());
    }
    let page = DomParser::new()?.parse_from_string(&html, SupportedType::TextHtml)?;
    let old = find("#matches").ok_or(JsValue::NULL)?;
    let new = page.get_element_by_id("matches").ok_or(JsValue::NULL)?;
    old.replace_with_with_node_1(&new)?;
    show("#pointer-glow", false);
    footer::reset_visibility()?;
    Ok(())
}
fn navigate(kind: Option<&str>, sort: Option<&str>, page: &str, replace: bool) {
    cancel();
    show("#history", false);
    let Some(i) = input("#q") else { return };
    let value = i.value();
    let q = value.trim();
    let Ok(url) = Url::new(&win().location().href().unwrap_or_default()) else {
        return;
    };
    let params = url.search_params();
    let current = params.get("type").unwrap_or_else(|| "all".into());
    let order = params.get("sort").unwrap_or_else(|| "relevance".into());
    params.set("q", q);
    params.set("type", kind.unwrap_or(&current));
    params.set("sort", sort.unwrap_or(&order));
    params.set("page", page);
    let path = if q.is_empty() {
        "/search".to_string()
    } else {
        format!("/search{}", url.search())
    };
    remember(q);
    let seq = REQUEST.get();
    show("[data-action=clear]", !q.is_empty());
    spawn_local(async move {
        let loaded = load(&path, seq).await;
        if REQUEST.get() != seq {
            return;
        }
        if loaded.is_err() {
            go(&path);
            return;
        }
        if let Ok(h) = win().history() {
            if replace {
                let _ = h.replace_state_with_url(&JsValue::NULL, "", Some(&path));
            } else if !win().location().href().unwrap_or_default().ends_with(&path) {
                let _ = h.push_state_with_url(&JsValue::NULL, "", Some(&path));
            }
        }
    });
}
pub fn action(action: &str, b: &Element) {
    match action {
        "clear" => {
            if let Some(i) = input("#q") {
                i.set_value("");
                navigate(None, None, "1", false);
                let _ = i.focus();
                let _ = history();
            }
        }
        "delete" => {
            let mut terms = recent();
            if let Some(idx) = b
                .get_attribute("data-pos")
                .and_then(|p| p.parse::<usize>().ok())
                .filter(|&v| v < terms.len())
            {
                terms.remove(idx);
                save(&terms);
                let _ = history();
            }
        }
        "forget" => {
            save(&[]);
            show("#history", false)
        }
        "all" | "post" | "skill" | "gallery" => navigate(Some(action), None, "1", false),
        n if n.parse::<u32>().is_ok() => navigate(None, None, n, false),
        _ => {
            if let Some(i) = input("#q") {
                i.set_value(&b.text_content().unwrap_or_default());
                let _ = i.focus();
                navigate(None, None, "1", false);
            }
        }
    }
}
pub fn init() -> Result<(), JsValue> {
    let Some(i) = input("#q") else { return Ok(()) };
    remember(i.value().trim());
    listen(&i, "focus", |_| {
        let _ = history();
    })?;
    listen(&i, "input", |_| {
        cancel();
        show("#history", false);
        show(
            "[data-action=clear]",
            input("#q").is_some_and(|i| !i.value().is_empty()),
        );
        TIMER.set(DEBOUNCE.with(|f| {
            win()
                .set_timeout_with_callback_and_timeout_and_arguments_0(
                    f.as_ref().unchecked_ref(),
                    350,
                )
                .ok()
        }));
    })?;
    listen(&doc(), "submit", |event| {
        event.prevent_default();
        navigate(None, None, "1", false)
    })?;
    listen(&doc(), "change", |event| {
        if let Some(select) = target(&event).filter(|v| v.id() == "order") {
            let order = js_sys::Reflect::get(&select, &"value".into())
                .ok()
                .and_then(|v| v.as_string());
            navigate(None, order.as_deref(), "1", false);
        }
    })?;
    listen(&win(), "popstate", |_| {
        cancel();
        let _ = win().location().reload();
    })
}
