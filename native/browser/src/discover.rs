use super::*;

fn filter(animate: bool) {
    let (Some(root), Some(q), Some(grid)) = (
        find("#skill-list"),
        input("#skill-query"),
        find("#skill-grid"),
    ) else {
        return;
    };
    let Ok(rows) =
        serde_json::from_str::<Value>(&root.get_attribute("data-rows").unwrap_or_default())
    else {
        return;
    };
    let source = root
        .get_attribute("data-source")
        .unwrap_or_else(|| "all".into());
    let category = root.get_attribute("data-category");
    let sort = root
        .get_attribute("data-skill-sort")
        .unwrap_or_else(|| "stars".into());
    let query = q.value();
    let filtering = !query.trim().is_empty() || source != "all" || category.is_some();
    let args = json!({"rows":rows,"source":source,"category":category,"sort":sort,"query":query});
    let Ok(result) = mindstack::dispatch("skills.select", &args) else {
        return;
    };
    let Some(ids) = result.as_array() else { return };
    for (key, selected, base, on, off) in [
        (
            "category",
            category.as_deref().unwrap_or_default(),
            "text-[10px] font-black px-2.5 py-1 rounded-full uppercase tracking-widest transition-all duration-200",
            "bg-blue-600 text-white shadow-sm",
            "bg-gray-50 text-gray-400 border border-gray-100 hover:border-blue-300 hover:text-blue-600",
        ),
        (
            "source",
            source.as_str(),
            "text-[10px] font-bold px-2.5 py-1 rounded-full transition-all duration-200",
            "bg-gray-900 text-white",
            "bg-gray-50 text-gray-400 border border-gray-100 hover:border-gray-300 hover:text-gray-600",
        ),
        (
            "skill-sort",
            sort.as_str(),
            "text-xs font-medium px-2 py-1 rounded-lg transition-colors",
            "text-blue-600 bg-blue-50",
            "text-gray-400 hover:text-gray-600",
        ),
    ] {
        for b in elements(&format!("#skill-list [data-action={key}]")) {
            let active = b.get_attribute("data-value").as_deref() == Some(selected);
            let _ = b.set_attribute("aria-pressed", if active { "true" } else { "false" });
            b.set_class_name(&format!("{base} {}", if active { on } else { off }));
        }
    }
    for el in elements("#skill-grid > div") {
        let _ = el.set_attribute("hidden", "");
    }
    for id in ids {
        if let Some(el) = find(&format!("#skill-{id}")) {
            let _ = el.remove_attribute("hidden");
            let _ = grid.append_child(&el);
        }
    }
    if animate {
        polish::blur_swap(&grid);
    }
    show("#skill-pages", !filtering);
    show("#skill-empty", filtering && ids.is_empty());
    show("#skill-none", !filtering && ids.is_empty());
    show("#skill-count", filtering);
    show("[data-action=skill-clear]", !query.is_empty());
    show("[data-action=all-categories]", category.is_some());
    if ids.is_empty() {
        caption("#skill-count", "没有匹配的技能")
    } else {
        caption("#skill-count", &format!("找到 {} 个技能", ids.len()))
    }
}
pub fn click(button: &Element, action: &str) {
    if matches!(
        action,
        "skills" | "trending" | "daily" | "weekly" | "growth"
    ) || button.closest("#skill-pages").ok().flatten().is_some()
    {
        let Ok(url) = web_sys::Url::new(&win().location().href().unwrap_or_default()) else {
            return;
        };
        let params = url.search_params();
        match action {
            "skills" | "trending" => {
                params.set("view", action);
                params.delete("page");
            }
            "daily" | "weekly" | "growth" => params.set("trending_tab", action),
            "1" => params.delete("page"),
            _ => params.set("page", action),
        }
        go(&format!("/skills{}", url.search()));
        return;
    }
    let Some(root) = find("#skill-list") else {
        return;
    };
    let value = button.get_attribute("data-value").unwrap_or_default();
    match action {
        "skill-reset" | "skill-clear" => {
            if let Some(q) = input("#skill-query") {
                q.set_value("")
            }
            if action == "skill-reset" {
                let _ = root.remove_attribute("data-category");
                let _ = root.remove_attribute("data-source");
            }
        }
        "all-categories" => {
            let _ = root.remove_attribute("data-category");
        }
        "category" if root.get_attribute("data-category").as_ref() == Some(&value) => {
            let _ = root.remove_attribute("data-category");
        }
        "source" | "category" | "skill-sort" => {
            let _ = root.set_attribute(&format!("data-{action}"), &value);
        }
        _ => return,
    }
    filter(true)
}
pub fn init() -> Result<(), JsValue> {
    if let Some(q) = input("#skill-query") {
        listen(&q, "input", |_| filter(true))?;
        filter(false)
    }
    Ok(())
}
