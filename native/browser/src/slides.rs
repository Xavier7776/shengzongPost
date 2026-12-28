use super::*;
thread_local! {
    static CURRENT:Cell<usize>=const{Cell::new(0)};
    static PAUSED:Cell<bool>=const{Cell::new(false)};
}
pub fn act(action: &str) {
    let Some(items) = find("#slides")
        .and_then(|s| s.get_attribute("data-items"))
        .and_then(|s| serde_json::from_str::<Vec<Value>>(&s).ok())
    else {
        return;
    };
    if items.is_empty() {
        return;
    }
    let current = CURRENT.get();
    if action == "pause" {
        let pause = !PAUSED.get();
        PAUSED.set(pause);
        if let Some(b) = find("#slides [data-action=pause]") {
            let _ = b.set_attribute(
                "aria-label",
                if pause {
                    "继续自动播放"
                } else {
                    "暂停自动播放"
                },
            );
            b.set_text_content(Some(if pause { "播放" } else { "暂停" }));
        }
        return;
    }
    let index = match action {
        "prev" => (current + items.len() - 1) % items.len(),
        "next" => (current + 1) % items.len(),
        _ => action
            .parse::<usize>()
            .ok()
            .filter(|&v| v < items.len())
            .unwrap_or(current),
    };
    CURRENT.set(index);
    let item = &items[index];
    caption("#slides h1", item["title"].as_str().unwrap_or_default());
    caption("#slides p", item["subtitle"].as_str().unwrap_or_default());
    for (i, img) in elements("#slides img").iter().enumerate() {
        let state = if i == index {
            "opacity-100 scale-100"
        } else {
            "opacity-0 scale-[1.03]"
        };
        img.set_class_name(&format!("absolute inset-0 w-full h-full object-cover transition-all duration-[1000ms] ease-in-out {state}"));
    }
    for (i, dot) in elements("#slides [aria-pressed]").iter().enumerate() {
        let _ = dot.set_attribute("aria-pressed", if i == index { "true" } else { "false" });
        let style = if i == index {
            "bg-white w-8"
        } else {
            "bg-white/50 w-3 hover:bg-white/70"
        };
        if let Some(track) = dot.first_element_child() {
            track.set_class_name(&format!(
                "h-1.5 rounded-full transition-all duration-500 {style}"
            ))
        }
    }
}
pub fn init() -> Result<(), JsValue> {
    if elements("#slides img").len() > 1
        && !win()
            .match_media("(prefers-reduced-motion: reduce)")?
            .is_some_and(|q| q.matches())
    {
        let tick = Closure::<dyn Fn()>::new(|| {
            if !PAUSED.get() {
                act("next")
            }
        });
        win().set_interval_with_callback_and_timeout_and_arguments_0(
            tick.as_ref().unchecked_ref(),
            5000,
        )?;
        tick.forget();
    }
    Ok(())
}
