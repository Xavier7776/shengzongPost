use super::*;
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{RequestInit, TouchEvent};

struct Gallery {
    images: Vec<Value>,
    visible: Vec<usize>,
    active: usize,
    category: String,
    tag: Option<String>,
    film: bool,
    dialog: HtmlDialogElement,
    liked: Vec<i64>,
    zoom: bool,
}
fn attr(selector: &str, key: &str, value: &str) {
    if let Some(el) = find(selector) {
        if el.get_attribute(key).as_deref() != Some(value) {
            let _ = el.set_attribute(key, value);
        }
    }
}
fn field<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}
fn stored(key: &str) -> Option<String> {
    win().local_storage().ok()??.get_item(key).ok()?
}
fn store(key: &str, value: &str) {
    if let Ok(Some(storage)) = win().local_storage() {
        let _ = storage.set_item(key, value);
    }
}
fn sync_url(id: Option<i64>) {
    if let Ok(url) = web_sys::Url::new(&win().location().href().unwrap_or_default()) {
        if let Some(id) = id {
            url.search_params().set("image", &id.to_string())
        } else {
            url.search_params().delete("image")
        }
        if let Ok(history) = win().history() {
            let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(&url.href()));
        }
    }
}
impl Gallery {
    fn filter(&mut self) {
        let query = input("#photo-query").map(|q| q.value()).unwrap_or_default();
        let Ok(state) = mindstack::dispatch(
            "gallery.select",
            &json!({"rows":self.images,"query":query,"category":self.category,"tag":self.tag}),
        ) else {
            return;
        };
        self.visible = state["indices"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|n| n.as_u64().map(|v| v as usize))
            .collect();
        if let Some(first) = self.visible.first() {
            if !self.visible.contains(&self.active) {
                self.active = *first
            }
        }
        let count = self.visible.len();
        for el in elements(".photo-empty") {
            let _ = el.toggle_attribute_with_force("hidden", count > 0);
        }
        for el in elements("[data-action=photo-reset]") {
            let _ = el.toggle_attribute_with_force("hidden", state["hasFilter"] != true);
        }
        show("[data-action=photo-clear]", !query.is_empty());
        for selector in ["#gallery-image", "#photo-label", "[data-action=expand]"] {
            show(selector, count > 0)
        }
        show("#photo-index", count > 1);
        for el in elements("[data-action=previous],[data-action=following]") {
            let _ = el.toggle_attribute_with_force("hidden", count < 2);
        }
        caption(
            "#gallery-total",
            &if count == 0 { self.images.len() } else { count }.to_string(),
        );
        caption("#gallery-count", &count.to_string());
        caption(
            "#gallery-archive h2",
            if self.film { "胶片带" } else { "瀑布流" },
        );
        attr(
            "#photo-grid",
            "data-view",
            if self.film { "film" } else { "masonry" },
        );
        self.arrange(false);
        for el in elements("#gallery [data-action]") {
            let key = el.get_attribute("data-action").unwrap_or_default();
            let (active, style) = if let Some(group) = key.strip_prefix("category:") {
                let active = group == self.category;
                (
                    active,
                    format!(
                        "rounded-full px-4 py-2 text-sm font-semibold transition-colors {}",
                        if !active {
                            "text-white/45 hover:text-white"
                        } else if group == "ALL" {
                            "bg-white/10 text-white"
                        } else {
                            "text-blue-500"
                        }
                    ),
                )
            } else if key == "photo-tag" {
                let active = el.get_attribute("data-tag") == self.tag;
                (
                    active,
                    format!(
                        "rounded-full border px-3 py-1.5 text-xs font-bold transition-colors {}",
                        if active {
                            "border-blue-600 bg-blue-600 text-white"
                        } else {
                            "border-gray-200 bg-white text-gray-500 hover:border-gray-400 hover:text-gray-900"
                        }
                    ),
                )
            } else if key == "film" || key == "masonry" {
                let active = self.film == (key == "film");
                (
                    active,
                    format!(
                        "flex items-center gap-2 rounded-xl border px-4 py-2 text-sm font-semibold transition-colors {}",
                        if active {
                            "border-white/25 bg-white/5 text-white"
                        } else {
                            "border-transparent text-white/45 hover:text-white"
                        }
                    ),
                )
            } else {
                continue;
            };
            el.set_class_name(&style);
            let _ = el.set_attribute("aria-pressed", if active { "true" } else { "false" });
        }
        self.paint();
    }
    fn arrange(&self, resized: bool) {
        let Some(grid) = find("#photo-grid") else {
            return;
        };
        let w = win()
            .inner_width()
            .ok()
            .and_then(|n| n.as_f64())
            .unwrap_or(1024.);
        let n = if w < 640. {
            2
        } else if w < 1024. {
            3
        } else {
            4
        };
        if resized && grid.get_attribute("data-columns").as_deref() == Some(&n.to_string()) {
            return;
        }
        let _ = grid.set_attribute("data-columns", &n.to_string());
        let mut cards = elements("[data-action=open-photo]");
        cards.sort_by_key(|el| {
            el.get_attribute("data-index")
                .and_then(|s| s.parse::<usize>().ok())
        });
        let mut heights = vec![0.0f64; n];
        let cols: Vec<_> = (0..n)
            .filter_map(|_| doc().create_element("div").ok())
            .collect();
        if cols.len() != n {
            return;
        }
        grid.set_inner_html("");
        if !self.film {
            for col in &cols {
                col.set_class_name("flex-1 min-w-0 flex flex-col gap-5");
                let _ = grid.append_child(col);
            }
        }
        for (i, card) in cards.iter().enumerate() {
            let pos = self.visible.binary_search(&i);
            let _ = card.toggle_attribute_with_force("hidden", pos.is_err());
            if let Ok(Some(b)) = card.query_selector("[data-featured]") {
                let _ = b.toggle_attribute_with_force("hidden", pos != Ok(0) || self.film);
            }
            if self.film {
                let _ = grid.append_child(card);
                continue;
            }
            let k = (0..n)
                .min_by(|a, b| heights[*a].total_cmp(&heights[*b]))
                .unwrap_or_default();
            let _ = cols[k].append_child(card);
            if pos.is_ok() {
                let image = &self.images[i];
                heights[k] += match (image["width"].as_f64(), image["height"].as_f64()) {
                    (Some(x), Some(y)) if x > 0. && y > 0. => y / x,
                    _ => 0.75,
                };
            }
        }
    }
    fn step(&mut self, delta: isize) {
        let Some(pos) = self.visible.iter().position(|i| *i == self.active) else {
            return;
        };
        self.active =
            self.visible[(pos as isize + delta).rem_euclid(self.visible.len() as isize) as usize];
        self.paint();
    }
    fn paint(&mut self) {
        let Some(pos) = self.visible.iter().position(|i| *i == self.active) else {
            return;
        };
        let count = self.visible.len();
        let image = &self.images[self.active];
        let title = field(image, "title");
        let id = image["id"].as_i64().unwrap_or_default();
        let liked = self.liked.contains(&id);
        caption("#photo-label h2", title);
        caption("#photo-label p", field(image, "category"));
        let next_src = field(image, "url");
        if let Some(img) = find("#gallery-image")
            && img.get_attribute("src").as_deref() != Some(next_src)
        {
            polish::blur_swap(&img);
        }
        attr("#gallery-image", "srcset", field(image, "srcset"));
        attr("#gallery-image", "src", next_src);
        attr(
            "[data-action=expand]",
            "aria-label",
            &format!("查看 {title}"),
        );
        for el in elements("[data-action=photo-like]") {
            let _ = el.set_attribute("aria-label", if liked { "已点赞" } else { "点赞" });
            let _ = el.set_attribute("aria-pressed", if liked { "true" } else { "false" });
            if let Ok(Some(n)) = el.query_selector("span") {
                n.set_text_content(Some(
                    &(image["likes"].as_i64().unwrap_or_default() + i64::from(liked)).to_string(),
                ));
            }
        }
        for (i, el) in elements("[data-action=pick]").iter().enumerate() {
            let index = self.visible.binary_search(&i);
            let _ = el.toggle_attribute_with_force("hidden", index.is_err());
            if let Ok(index) = index {
                el.set_text_content(Some(&format!("{:02}", index + 1)));
                let _ = el.set_attribute(
                    "aria-label",
                    &format!(
                        "切换到作品 {}：{}",
                        index + 1,
                        field(&self.images[i], "title")
                    ),
                );
                let _ =
                    el.set_attribute("aria-current", if index == pos { "true" } else { "false" });
                el.set_class_name(&format!(
                    "h-11 border-l-2 pl-4 pr-1 font-mono text-xs transition-all {}",
                    if index == pos {
                        "border-blue-500 text-white"
                    } else {
                        "border-white/15 text-white/45 hover:border-white/40 hover:text-white/80"
                    }
                ));
            }
        }
        for (key, label, idx) in [
            ("previous", "上一张", (pos + count - 1) % count),
            ("following", "下一张", (pos + 1) % count),
        ] {
            let other = &self.images[self.visible[idx]];
            let selector = format!("#gallery section [data-action={key}]");
            attr(
                &selector,
                "aria-label",
                &format!("{label}：{}", field(other, "title")),
            );
            attr(&format!("{selector} img"), "srcset", field(other, "srcset"));
            attr(&format!("{selector} img"), "src", field(other, "url"));
        }
        if self.dialog.open() {
            sync_url(Some(id));
            caption("#photo-name", title);
            caption(
                "#photo-details",
                &format!(
                    "{} · {} × {}  {}",
                    field(image, "category"),
                    image["width"],
                    image["height"],
                    field(image, "description")
                ),
            );
            caption("#photo-number", &format!("{:02} / {count:02}", pos + 1));
            attr("#photo-large", "src", field(image, "url"));
            attr("#photo-large", "alt", title);
            self.scale(false);
        }
    }
    fn scale(&mut self, zoom: bool) {
        self.zoom = zoom;
        if let Some(img) =
            find("#photo-large").and_then(|n| n.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let _ = img
                .style()
                .set_property("transform", if zoom { "scale(2)" } else { "scale(1)" });
        }
    }
    fn update_hearts(&self) {
        for (i, img) in self.images.iter().enumerate() {
            if img["id"]
                .as_i64()
                .is_some_and(|id| self.liked.contains(&id))
            {
                let card = format!("[data-action=open-photo][data-index='{i}']");
                for number in elements(&format!("{card} [data-grid-count]")) {
                    number.set_text_content(Some(
                        &(img["likes"].as_i64().unwrap_or_default() + 1).to_string(),
                    ));
                }
                for heart in elements(&format!("{card} svg")) {
                    let _ = heart.set_attribute("fill", "currentColor");
                }
                attr(
                    &format!("{card} [data-action=grid-like]"),
                    "aria-pressed",
                    "true",
                );
            }
        }
    }
    fn like(&mut self, index: usize) {
        let Some(id) = self.images.get(index).and_then(|v| v["id"].as_i64()) else {
            return;
        };
        if self.liked.contains(&id) {
            return;
        }
        self.liked.push(id);
        self.update_hearts();
        if let Some(btn) = find("[data-action=photo-like]") {
            polish::spark(&btn);
        }
        store("gallery_liked_ids", &json!(self.liked).to_string());
        self.paint();
        let init = RequestInit::new();
        init.set_method("POST");
        spawn_local(async move {
            let request = win().fetch_with_str_and_init(&format!("/api/gallery/{id}/like"), &init);
            let _ = JsFuture::from(request).await;
        });
    }
    fn act(&mut self, key: &str, el: &Element) {
        match key {
            "expand" | "pick" | "open-photo" => {
                if let Some(i) = el
                    .get_attribute("data-index")
                    .and_then(|v| v.parse().ok())
                    .filter(|i| self.visible.contains(i))
                {
                    self.active = i;
                }
                if key != "pick" && !self.dialog.open() {
                    let _ = self.dialog.show_modal();
                }
                self.paint();
                return;
            }
            "photo-tag" => {
                let tag = el.get_attribute("data-tag");
                self.tag = if self.tag == tag { None } else { tag };
            }
            "photo-clear" | "photo-reset" => {
                if let Some(q) = input("#photo-query") {
                    q.set_value("")
                }
                if key == "photo-reset" {
                    self.category = "ALL".into();
                    self.tag = None;
                }
            }
            "masonry" | "film" => {
                self.film = key == "film";
                store("gallery_view", key);
                self.filter();
                if let Some(el) = find("#gallery-archive") {
                    el.scroll_into_view()
                }
                return;
            }
            "previous" => return self.step(-1),
            "following" => return self.step(1),
            "dismiss" => {
                self.dialog.close();
                return;
            }
            "zoom" => return self.scale(!self.zoom),
            "details" => {
                if let Some(info) = find("#photo-details") {
                    let _ = info.toggle_attribute("hidden");
                }
                return;
            }
            "share" => {
                if let Ok(url) = win().location().href() {
                    let promise = win().navigator().clipboard().write_text(&url);
                    spawn_local(async move {
                        if JsFuture::from(promise).await.is_ok() {
                            attr("[data-action=share]", "aria-label", "已复制");
                        }
                    });
                }
                return;
            }
            "photo-like" => return self.like(self.active),
            "grid-like" => {
                if let Some(i) = el.get_attribute("data-index").and_then(|s| s.parse().ok()) {
                    self.like(i)
                }
                return;
            }
            _ => {
                if let Some(cat) = key.strip_prefix("category:") {
                    self.category = cat.into()
                } else {
                    return;
                }
            }
        }
        self.filter()
    }
}

pub fn init() -> Result<(), JsValue> {
    let Some(root) = find("#gallery") else {
        return Ok(());
    };
    let Some(dialog) = find("#photo-view").and_then(|n| n.dyn_into::<HtmlDialogElement>().ok())
    else {
        return Ok(());
    };
    let initial = root
        .get_attribute("data-initial")
        .and_then(|s| s.parse().ok());
    let images = serde_json::from_str(&root.get_attribute("data-rows").unwrap_or_default())
        .unwrap_or_default();
    let state = Rc::new(RefCell::new(Gallery {
        images,
        dialog: dialog.clone(),
        active: initial.unwrap_or_default(),
        visible: vec![],
        tag: None,
        category: "ALL".into(),
        zoom: false,
        film: stored("gallery_view").as_deref() == Some("film"),
        liked: stored("gallery_liked_ids")
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default(),
    }));
    if initial.is_some() {
        dialog.show_modal()?;
    }
    state.borrow_mut().filter();
    state.borrow().update_hearts();
    let g = state.clone();
    listen(&win(), "resize", move |_| g.borrow().arrange(true))?;
    let g = state.clone();
    if let Some(q) = input("#photo-query") {
        listen(&q, "input", move |_| g.borrow_mut().filter())?
    }
    let g = state.clone();
    listen(&root, "click", move |e| {
        let Some(el) = target(&e) else { return };
        if el.id() == "photo-view" {
            g.borrow().dialog.close();
            return;
        }
        if let Ok(Some(b)) = el.closest("[data-action]") {
            g.borrow_mut()
                .act(&b.get_attribute("data-action").unwrap_or_default(), &b)
        }
    })?;
    listen(&dialog, "close", |_| {
        sync_url(None);
        show("#photo-details", false);
        attr("[data-action=share]", "aria-label", "分享")
    })?;
    let g = state.clone();
    listen(&doc(), "keydown", move |e| {
        if target(&e).is_some_and(|el| el.id() == "photo-query") {
            return;
        }
        let Some(key) = e.dyn_ref::<KeyboardEvent>() else {
            return;
        };
        let mut gallery = g.borrow_mut();
        match key.key().as_str() {
            "ArrowLeft" => gallery.step(-1),
            "ArrowRight" => gallery.step(1),
            "i" | "I" if gallery.dialog.open() => gallery.act("details", &root),
            _ => return,
        }
        e.prevent_default()
    })?;
    let x = Rc::new(Cell::new(0));
    let start = x.clone();
    listen(&dialog, "touchstart", move |ev| {
        if let Some(t) = ev.dyn_ref::<TouchEvent>().and_then(|e| e.touches().get(0)) {
            start.set(t.client_x());
        }
    })?;
    listen(&dialog, "touchend", move |ev| {
        if let Some(t) = ev
            .dyn_ref::<TouchEvent>()
            .and_then(|e| e.changed_touches().get(0))
        {
            let dx = t.client_x() - x.get();
            if dx.abs() > 48 && !state.borrow().zoom {
                state.borrow_mut().step(if dx < 0 { 1 } else { -1 })
            }
        }
    })
}
