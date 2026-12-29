//! Interactions specific to the notebook directory browser.
use super::*;

fn preference() -> String {
    format!("notes:{}:view", owner())
}

fn view(mode: &str) {
    let mode = if mode == "grid" { "grid" } else { "list" };
    if let Some(list) = find("#note-results") {
        set(&list, "data-view", mode);
    }
    for b in elements("[data-note-view]") {
        set(&b, "aria-pressed", attr(&b, "data-note-view") == mode);
    }
}

fn order() -> Outcome<()> {
    let mode = value("#library-order");
    let list = el("#note-results")?;
    let mut notes = elements("#note-results [data-entry]")
        .into_iter()
        .map(|e| {
            let title = e
                .query_selector("a.noteLink")
                .ok()
                .flatten()
                .map(|a| attr(&a, "title"))
                .unwrap_or_default();
            let rank = attr(&e, "data-rank").parse::<usize>().unwrap_or_default();
            (rank, title, e)
        })
        .collect::<Vec<_>>();
    let locale = js_sys::Array::of1(&"zh-CN".into());
    let opts = js_sys::Object::new();
    js_sys::Reflect::set(&opts, &"numeric".into(), &true.into())?;
    notes.sort_by(|a, b| match mode.as_str() {
        "name" => js_sys::JsString::from(a.1.as_str())
            .locale_compare(&b.1, &locale, &opts)
            .cmp(&0)
            .then(a.0.cmp(&b.0)),
        "oldest" => b.0.cmp(&a.0),
        _ => a.0.cmp(&b.0),
    });
    for (_, _, entry) in notes {
        list.append_child(&entry)?;
    }
    Ok(())
}

fn close_menus(except: Option<&Element>) {
    for menu in elements(".noteMore[open]") {
        if Some(&menu) != except {
            let _ = menu.remove_attribute("open");
        }
    }
}

pub(super) fn init() -> Outcome<()> {
    let Some(sort) = find("#library-order") else {
        return Ok(());
    };
    if let Ok(Some(store)) = win().local_storage()
        && let Ok(Some(mode)) = store.get_item(&preference())
    {
        view(&mode);
    }
    listen(&sort, "change", |_| {
        let _ = order();
    })?;
    if win().location().hash().as_deref() == Ok("#library-filter") {
        focus_search();
    }
    listen(&doc(), "click", |e| {
        let menu = target(&e).and_then(|el| el.closest(".noteMore").ok().flatten());
        close_menus(menu.as_ref());
        if let Some(menu) = menu
            && let Ok(Some(summary)) = menu.query_selector("summary")
        {
            let rect = summary.get_bounding_client_rect();
            let height = win()
                .inner_height()
                .ok()
                .and_then(|h| h.as_f64())
                .unwrap_or_default();
            let _ = menu.toggle_attribute_with_force(
                "data-above",
                rect.bottom() + 110. > height && rect.top() > 125.,
            );
        }
    })?;
    listen(&doc(), "keydown", |e| {
        if e.dyn_ref::<KeyboardEvent>()
            .is_some_and(|k| k.key() == "Escape")
            && let Some(menu) = find(".noteMore[open]")
        {
            close_menus(None);
            if let Ok(Some(s)) = menu.query_selector("summary") {
                let _ = s.unchecked_into::<HtmlElement>().focus();
            }
        }
    })
}

pub(super) fn focus_search() {
    if let Some(i) = input("#library-filter") {
        let _ = i.focus();
        i.select();
    } else {
        go("/notes?list#library-filter")
    }
}

pub(super) async fn click(b: &Element) -> Outcome<bool> {
    if let Some(mode) = b.get_attribute("data-note-view") {
        view(&mode);
        if let Ok(Some(store)) = win().local_storage() {
            let _ = store.set_item(&preference(), &mode);
        }
    } else if let Some(path) = b.get_attribute("data-link-copy") {
        let url = win().location().origin()? + &path;
        let copied =
            wasm_bindgen_futures::JsFuture::from(win().navigator().clipboard().write_text(&url))
                .await
                .is_ok();
        close_menus(None);
        if !copied {
            win().prompt_with_message_and_default("请复制笔记链接", &url)?;
        } else {
            caption("#note-status", "链接已复制");
            let cb = Closure::once_into_js(|| caption("#note-status", ""));
            win()
                .set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(), 1700)?;
        }
    } else if b.id() == "reset-note-search" {
        assign("#library-filter", "");
        search(String::new());
        focus_search();
    } else if b.has_attribute("data-dismiss-shelf") {
        let host = el("#notes-host")?;
        set(&host, "data-left", false);
        set(&host, "data-right", false);
    } else {
        return Ok(false);
    }
    Ok(true)
}
