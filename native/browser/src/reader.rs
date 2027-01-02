use super::*;
pub fn close() {
    if let Some(el) = find(".reader-settings") {
        let _ = el.remove_attribute("open");
    }
}
pub fn apply(action: &str) {
    let Some(article) = find(".technical-reader-article") else {
        return;
    };
    let learn = article.class_list().contains("is-learn");
    let storage = win().local_storage().ok().flatten();
    let font_key = if learn {
        "learn-reader-font-size"
    } else {
        "blog-reader-font-size"
    };
    let from_store = |k: &str| storage.as_ref()?.get_item(k).ok().flatten();
    let value = |attr: &str, key: &str| {
        if action.is_empty() {
            from_store(key)
        } else {
            article.get_attribute(attr)
        }
    };
    let size = value("data-size", font_key)
        .and_then(|s| s.parse::<i32>().ok())
        .filter(|n| (14..=24).contains(n))
        .unwrap_or(if learn { 20 } else { 16 });
    let size = match action {
        "reader-larger" => size + 2,
        "reader-smaller" => size - 2,
        _ => size,
    }
    .clamp(14, 24);
    let current = value("data-theme", "blog-reader-mode").unwrap_or_default();
    let mode = match action.strip_prefix("reader-") {
        Some(m @ ("default" | "sepia" | "dark")) => m,
        _ if matches!(current.as_str(), "default" | "sepia" | "dark") => &current,
        _ => "dark",
    };
    let _ = article.set_attribute("data-theme", mode);
    let _ = article.set_attribute("data-size", &size.to_string());
    let _ = article.set_attribute("style", &format!("--reader-font-size:{size}px"));
    if matches!(action, "reader-default" | "reader-sepia" | "reader-dark") {
        polish::blur_swap(&article);
    }
    for name in ["default", "sepia", "dark"] {
        let _ = article
            .class_list()
            .toggle_with_force(&format!("reader-mode-{name}"), mode == name);
        if let Some(b) = find(&format!("[data-action=reader-{name}]")) {
            let _ = b.set_attribute("aria-pressed", if name == mode { "true" } else { "false" });
        }
    }
    caption(".reader-font-controls output", &format!("{size}px"));
    for (name, disabled) in [("larger", size == 24), ("smaller", size == 14)] {
        if let Some(b) = find(&format!("[data-action=reader-{name}]")) {
            let _ = b.toggle_attribute_with_force("disabled", disabled);
        }
    }
    if let Some(store) = storage {
        match action {
            "reader-smaller" | "reader-larger" => {
                let _ = store.set_item(font_key, &size.to_string());
            }
            "" => {}
            _ => {
                let _ = store.set_item("blog-reader-mode", mode);
            }
        }
    }
}
pub fn init() -> Result<(), JsValue> {
    if find(".reader-settings").is_none() {
        return Ok(());
    }
    apply("");
    listen(&win(), "storage", |_| apply(""))?;
    listen(&doc(), "pointerdown", |e| {
        if target(&e).is_some_and(|v| v.closest(".reader-toolbar").ok().flatten().is_none()) {
            close()
        }
    })
}
