//! Single page-level event delegation. No React hydration or JavaScript application state.
mod account;
mod admin;
mod clipboard;
mod community;
mod discover;
mod documents;
mod exams;
mod gallery;
mod library;
mod media;
mod reader;
mod research;
mod search;
mod shop;
mod slides;
mod study;

use serde_json::{Value, json};
use std::cell::Cell;
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::{
    Document, Element, Event, HtmlDialogElement, HtmlInputElement, KeyboardEvent, window,
};

fn win() -> web_sys::Window {
    window().expect("browser")
}
fn doc() -> Document {
    win().document().expect("document")
}
fn find(selector: &str) -> Option<Element> {
    doc().query_selector(selector).ok().flatten()
}
fn input(selector: &str) -> Option<HtmlInputElement> {
    find(selector)?.dyn_into().ok()
}
fn elements(selector: &str) -> Vec<Element> {
    let Ok(nodes) = doc().query_selector_all(selector) else {
        return vec![];
    };
    (0..nodes.length())
        .filter_map(|i| nodes.get(i)?.dyn_into().ok())
        .collect()
}
fn show(selector: &str, visible: bool) {
    if let Some(el) = find(selector) {
        let _ = el.toggle_attribute_with_force("hidden", !visible);
    }
}
fn caption(selector: &str, s: &str) {
    if let Some(el) = find(selector) {
        el.set_text_content(Some(s))
    }
}
fn listen(
    target: &web_sys::EventTarget,
    event: &str,
    f: impl FnMut(Event) + 'static,
) -> Result<(), JsValue> {
    let cb = Closure::<dyn FnMut(Event)>::new(f);
    target.add_event_listener_with_callback(event, cb.as_ref().unchecked_ref())?;
    // One listener per event for this document's lifetime.
    cb.forget();
    Ok(())
}
fn target(e: &Event) -> Option<Element> {
    e.target()?.dyn_into().ok()
}
fn go(path: &str) {
    if path.starts_with('/') && !path.starts_with("//") && !path.contains('\\') {
        let _ = win().location().assign(path);
    }
}
fn drawer() -> Option<HtmlDialogElement> {
    find("#drawer")?.dyn_into().ok()
}
fn scroll(last: &Cell<f64>) {
    let Some(bar) = find("#bar") else { return };
    let y = win().scroll_y().unwrap_or_default();
    let previous = last.replace(y);
    let hidden = !drawer().is_some_and(|d| d.open())
        && y > 240.
        && (y > previous || y >= previous - 4. && bar.class_list().contains("-translate-y-full"));
    let mode = if y > 20. {
        "bg-white/80 backdrop-blur-xl border-b border-gray-100 py-4"
    } else {
        "bg-transparent py-6"
    };
    let offset = if hidden {
        "-translate-y-full"
    } else {
        "translate-y-0"
    };
    if !bar.class_list().contains("reader-site-nav") {
        bar.set_class_name(&format!(
            "fixed top-0 left-0 right-0 z-50 transition-all duration-500 {offset} {mode}"
        ));
    }
    let height = doc().document_element().map_or(1., |root| {
        root.scroll_height() as f64
            - win()
                .inner_height()
                .ok()
                .and_then(|h| h.as_f64())
                .unwrap_or(0.)
    });
    let ratio = (y / height.max(1.)).clamp(0., 1.);
    if let Some(progress) = find("#progress") {
        let _ = progress.set_attribute(
            "style",
            &format!(
                "transform:scaleX({ratio});opacity:{}",
                u8::from(ratio > 0.005)
            ),
        );
    }
    show("#top", y > 300.);
}

fn filter() {
    let (Some(root), Some(field)) = (find("#blog"), input("#filter")) else {
        return;
    };
    let query = field.value().trim().to_lowercase();
    let mixed = root.has_attribute("data-mixed") && query.is_empty();
    let filtering = !query.is_empty() || root.has_attribute("data-tag");
    let mut count = 0;
    for row in elements("[data-filter]") {
        let found = query.is_empty()
            || row
                .get_attribute("data-filter")
                .unwrap_or_default()
                .contains(&query);
        if found {
            count += 1
        }
        let _ = row.toggle_attribute_with_force(
            "hidden",
            !found || mixed && row.has_attribute("data-featured"),
        );
    }
    show("#mixed", mixed);
    show("#filters", !mixed);
    show("#count", filtering);
    show("#empty", filtering && count == 0);
    show("#pagination", query.is_empty());
    show("[data-action=clear]", !field.value().is_empty());
    if count == 0 {
        caption("#count", "没有匹配的文章")
    } else {
        caption("#count", &format!("找到 {count} 篇文章"))
    }
    if let Some(a) = find("#global") {
        let link = if query.is_empty() {
            "/search".into()
        } else {
            format!(
                "/search?q={}",
                js_sys::encode_uri_component(field.value().trim())
            )
        };
        let _ = a.set_attribute("href", &link);
    }
}
fn article_history() {
    let Ok(Some(storage)) = win().local_storage() else {
        return;
    };
    let key = "arc_reading_history";
    let mut recent = storage
        .get_item(key)
        .ok()
        .flatten()
        .and_then(|v| serde_json::from_str::<Vec<Value>>(&v).ok())
        .unwrap_or_default();
    if let Some(el) = find("[data-post]") {
        let slug = el.get_attribute("data-post").unwrap_or_default();
        recent.retain(|v| v["slug"] != slug);
        recent.insert(0,json!({"slug":slug,"title":el.get_attribute("data-title"),"readAt":String::from(js_sys::Date::new_0().to_iso_string())}));
        recent.truncate(20);
        let _ = storage.set_item(key, &json!(recent).to_string());
    }
    for row in elements("[data-slug]") {
        if recent
            .iter()
            .any(|v| v["slug"].as_str() == row.get_attribute("data-slug").as_deref())
        {
            if let Ok(Some(title)) = row.query_selector("h3") {
                let _ = title.class_list().replace("text-gray-900", "text-gray-400");
                if let Ok(mark) = doc().create_element("span") {
                    mark.set_class_name("ml-2 text-[10px] font-bold text-gray-300 align-middle");
                    mark.set_text_content(Some("已读"));
                    let _ = title.append_child(&mark);
                }
            }
        }
    }
}
fn click(e: Event) {
    let Some(el) = target(&e) else { return };
    if el.closest("#query").ok().flatten().is_none() {
        show("#history", false)
    }
    let Some(button) = el.closest("[data-action]").ok().flatten() else {
        return;
    };
    let action = button.get_attribute("data-action").unwrap_or_default();
    if button.closest("#discover").ok().flatten().is_some() {
        return discover::click(&button, &action);
    }
    match action.as_str() {
        "print" => {
            let _ = win().print();
        }
        "grow" | "shrink" => documents::resize(action == "grow"),
        "menu" => {
            if let Some(d) = drawer() {
                if d.show_modal().is_ok() {
                    let _ = button.set_attribute("aria-expanded", "true");
                }
            }
        }
        "close" => {
            if let Some(d) = drawer() {
                d.close()
            }
        }
        "top" => win().scroll_to_with_x_and_y(0., 0.),
        "bookmark" => account::bookmark(button, true),
        a if a.starts_with("reader-") => reader::apply(a),
        _ if button.closest("#slides").ok().flatten().is_some() => slides::act(&action),
        _ if button.closest("#search").ok().flatten().is_some() => search::action(&action, &button),
        "clear" => {
            if let Some(i) = input("#filter") {
                i.set_value("");
                filter();
                let _ = i.focus();
            }
        }
        "sort" => {
            if let Some(list) = find("#items") {
                for child in elements("#items > div").iter().rev() {
                    let _ = list.append_child(child);
                }
                let old = button.text_content().unwrap_or_default() == "最新优先";
                button.set_text_content(Some(if old { "最早优先" } else { "最新优先" }));
            }
        }
        _ if button.closest("#pagination").ok().flatten().is_some() => {
            if let Ok(url) = web_sys::Url::new(&win().location().href().unwrap_or_default()) {
                if action == "1" {
                    url.search_params().delete("page")
                } else {
                    url.search_params().set("page", &action)
                }
                go(&format!("/blog{}", url.search()));
            }
        }
        _ => {}
    }
}
fn key(e: Event) {
    let Some(k) = e.dyn_ref::<KeyboardEvent>() else {
        return;
    };
    if k.is_composing() {
        return;
    }
    if (k.ctrl_key() || k.meta_key()) && k.key().eq_ignore_ascii_case("k") {
        e.prevent_default();
        go("/search");
        return;
    }
    if k.key() == "Escape" {
        show("#history", false);
        reader::close()
    }
    if find("[data-post]").is_none()
        || target(&e).is_some_and(|el| {
            el.closest("input,textarea,select,[contenteditable]")
                .ok()
                .flatten()
                .is_some()
        })
    {
        return;
    }
    let selector = match k.key().as_str() {
        "t" | "T" | "Home" => {
            win().scroll_to_with_x_and_y(0., 0.);
            return;
        }
        "ArrowLeft" => "[data-prev]",
        "ArrowRight" => "[data-next]",
        _ => return,
    };
    if let Some(href) =
        find(selector).and_then(|el| el.get_attribute(selector.trim_matches(['[', ']'])))
    {
        go(&href)
    }
}
#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    if find("#research-host").is_some() {
        return research::init();
    }
    media::init()?;
    community::init()?;
    admin::init()?;
    library::init()?;
    exams::init()?;
    if find("#study-support").is_some() {
        return study::init();
    }
    listen(&doc(), "click", click)?;
    listen(&doc(), "keydown", key)?;
    if let Some(d) = drawer() {
        listen(&d, "close", |_| {
            if let Some(b) = find("[data-action=menu]") {
                let _ = b.set_attribute("aria-expanded", "false");
            }
        })?;
        listen(&win(), "resize", |_| {
            if win()
                .inner_width()
                .ok()
                .and_then(|w| w.as_f64())
                .is_some_and(|w| w >= 768.)
            {
                if let Some(d) = drawer() {
                    d.close()
                }
            }
        })?;
    }
    let last = Cell::new(0.);
    scroll(&last);
    listen(&win(), "scroll", move |_| scroll(&last))?;
    if let Some(field) = input("#filter") {
        listen(&field, "input", |_| filter())?;
    }
    if input("#q").is_some() {
        search::init()?
    }
    if find("#slides").is_some() {
        slides::init()?
    }
    article_history();
    account::init()?;
    shop::init()?;
    reader::init()?;
    documents::init()?;
    discover::init()?;
    gallery::init()?;
    footer()?;
    for el in elements("[data-card]") {
        let item = el.clone();
        listen(&el, "mousemove", move |e| {
            let Some(mouse) = e.dyn_ref::<web_sys::MouseEvent>() else {
                return;
            };
            let rect = item.get_bounding_client_rect();
            let x = (rect.top() + rect.height() / 2. - mouse.client_y() as f64) / 15.;
            let y = (rect.left() + rect.width() / 2. - mouse.client_x() as f64) / 15.;
            let _=item.set_attribute("style",&format!("transform:perspective(1000px) rotateX({x}deg) rotateY({y}deg) scale3d(1.02,1.02,1);box-shadow:0 20px 40px -10px rgba(0,0,0,0.1)"));
        })?;
        let item = el.clone();
        listen(&el, "mouseleave", move |_| {
            let _ = item.remove_attribute("style");
        })?;
    }
    if let Some(root) = doc().document_element() {
        root.set_attribute("data-ready", "true")?;
    }
    Ok(())
}

fn footer() -> Result<(), JsValue> {
    if win()
        .match_media("(prefers-reduced-motion: reduce)")?
        .is_some_and(|v| v.matches())
    {
        return Ok(());
    }
    let (Some(svg), Some(art), Some(gradient), Some(scale)) = (
        find("#signature"),
        find("#signature-art"),
        find("#ripple"),
        find("#warp-scale"),
    ) else {
        return Ok(());
    };
    let bounds = svg.clone();
    let timer = Cell::new(0);
    let reset = art.clone();
    let relax = Closure::<dyn Fn()>::new(move || {
        let _ = reset.remove_attribute("filter");
    });
    listen(&svg, "mousemove", move |ev| {
        let Some(m) = ev.dyn_ref::<web_sys::MouseEvent>() else {
            return;
        };
        let rect = bounds.get_bounding_client_rect();
        let _ = gradient.set_attribute(
            "cx",
            &((m.client_x() as f64 - rect.left()) * 2299. / rect.width()).to_string(),
        );
        let _ = gradient.set_attribute(
            "cy",
            &((m.client_y() as f64 - rect.top()) * 600. / rect.height()).to_string(),
        );
        let _ = scale.set_attribute(
            "scale",
            &(m.movement_x() as f64 * 3.).clamp(-95., 95.).to_string(),
        );
        let _ = art.set_attribute("filter", "url(#warp)");
        win().clear_timeout_with_handle(timer.get());
        if let Ok(id) = win().set_timeout_with_callback_and_timeout_and_arguments_0(
            relax.as_ref().unchecked_ref(),
            130,
        ) {
            timer.set(id)
        }
    })
}
