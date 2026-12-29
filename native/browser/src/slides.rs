use super::*;
thread_local! {
    static CURRENT:Cell<usize>=const{Cell::new(0)};
    static PAUSED: Cell<bool> = const { Cell::new(false) };
    static TIMER: Cell<Option<i32>> = const { Cell::new(None) };
    static TICK: Closure<dyn Fn()> = Closure::new(|| act("next"));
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
        let _ = autoplay();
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
fn reveal() -> Result<(), JsValue> {
    let cb = Closure::<dyn FnMut(js_sys::Array, web_sys::IntersectionObserver)>::new(
        |entries: js_sys::Array, observer: web_sys::IntersectionObserver| {
            for entry in entries.iter() {
                let e = entry.unchecked_into::<web_sys::IntersectionObserverEntry>();
                let classes = e.target().class_list();
                if e.is_intersecting() {
                    let _ = classes.replace("opacity-0", "opacity-100");
                    let _ = classes.replace("translate-y-8", "translate-y-0");
                    observer.unobserve(&e.target());
                } else {
                    let _ = classes.replace("opacity-100", "opacity-0");
                    let _ = classes.replace("translate-y-0", "translate-y-8");
                }
            }
        },
    );
    let opts = web_sys::IntersectionObserverInit::new();
    opts.set_threshold(&JsValue::from_f64(0.1));
    let observer =
        web_sys::IntersectionObserver::new_with_options(cb.as_ref().unchecked_ref(), &opts)?;
    for el in elements("[data-reveal]") {
        observer.observe(&el);
    }
    cb.forget();
    Ok(())
}
fn autoplay() -> Result<(), JsValue> {
    if let Some(id) = TIMER.take() {
        win().clear_interval_with_handle(id);
    }
    if !PAUSED.get()
        && elements("#slides img").len() > 1
        && !win()
            .match_media("(prefers-reduced-motion: reduce)")?
            .is_some_and(|q| q.matches())
    {
        let id = TICK.with(|tick| {
            win().set_interval_with_callback_and_timeout_and_arguments_0(
                tick.as_ref().unchecked_ref(),
                5000,
            )
        })?;
        TIMER.set(Some(id));
    }
    Ok(())
}
// Keep the caption and controls usable if a remote slide is unavailable.
// An image can finish (or fail) before Wasm starts.
fn recover_images() {
    let images = elements("#slides img")
        .into_iter()
        .filter_map(|e| e.dyn_into::<web_sys::HtmlImageElement>().ok())
        .collect::<Vec<_>>();
    let Some(src) = images
        .iter()
        .find(|img| img.natural_width() > 0)
        .map(|img| img.current_src())
    else {
        return;
    };
    for img in images {
        if img.complete() && img.natural_width() == 0 && !img.has_attribute("data-fallback") {
            let _ = img.set_attribute("data-fallback", "");
            let _ = img.remove_attribute("srcset");
            img.set_src(&src);
        }
    }
}
pub fn init() -> Result<(), JsValue> {
    let _ = reveal();
    for img in elements("#slides img") {
        listen(&img, "load", |_| recover_images())?;
        listen(&img, "error", |_| recover_images())?;
    }
    recover_images();
    autoplay()
}
