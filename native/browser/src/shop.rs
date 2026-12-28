use super::*;
use account::{data, request};
use std::cell::RefCell;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{DomParser, HtmlElement, MouseEvent, SupportedType};

fn select(tab: &str) {
    show("[data-catalog=frames]", tab == "frames");
    show("[data-catalog=cursors]", tab == "cursors");
}
async fn fragment(url: &str, selector: &str) -> Result<Element, JsValue> {
    let r = request(url, "GET", &Value::Null, None).await?;
    if r.status() != 200 {
        return Err("page".into());
    }
    let html = JsFuture::from(r.text()?).await?.as_string().ok_or("html")?;
    DomParser::new()?
        .parse_from_string(&html, SupportedType::TextHtml)?
        .query_selector(selector)?
        .ok_or("missing".into())
}
fn message(text: &str, ok: bool) -> Result<(), JsValue> {
    let list = find("[data-catalog]:not([hidden]) [data-products]>div").ok_or("list")?;
    if let Some(old) = find("#shop-message") {
        old.remove()
    }
    let msg = doc().create_element("div")?;
    msg.set_id("shop-message");
    msg.set_attribute("role", "status")?;
    msg.set_class_name(if ok {
        "text-sm font-bold px-4 py-3 rounded-xl bg-green-50 text-green-700"
    } else {
        "text-sm font-bold px-4 py-3 rounded-xl bg-red-50 text-red-600"
    });
    msg.set_text_content(Some(text));
    let after = list.first_child().and_then(|n| n.next_sibling());
    list.insert_before(&msg, after.as_ref())?;
    let clear = Closure::once_into_js(move || msg.remove());
    win().set_timeout_with_callback_and_timeout_and_arguments_0(clear.unchecked_ref(), 3000)?;
    Ok(())
}
async fn refresh(owner: &str, tab: &str) -> Result<(), JsValue> {
    let next = fragment("/shop", "#shop").await?;
    if next.get_attribute("data-owner").as_deref() != Some(owner) {
        win().location().reload()?;
        return Err("account".into());
    }
    find("#shop")
        .ok_or("shop")?
        .replace_with_with_node_1(&next)?;
    select(tab);
    previews();
    Ok(())
}
async fn act(tab: &str, owner: &str, mut action: String) -> Result<(), JsValue> {
    let raw = find("[data-catalog]:not([hidden]) [data-products]")
        .and_then(|el| el.get_attribute("data-rows"))
        .ok_or("rows")?;
    let rows: Value = serde_json::from_str(&raw).map_err(|_| "rows")?;
    for _ in 0..2 {
        let cmd = mindstack::dispatch(
            "shop.action",
            &json!({"action":action,"tab":tab,"rows":rows}),
        )
        .map_err(JsValue::from_str)?;
        let r = request(
            cmd["url"].as_str().ok_or("url")?,
            "POST",
            &cmd["body"],
            Some(owner),
        )
        .await?;
        if !r.ok() {
            let error = data(&r).await?;
            refresh(owner, tab).await?;
            return message(error["error"].as_str().unwrap_or("操作失败"), false);
        }
        if let Some(next) = cmd["next"].as_str() {
            action = next.into();
            continue;
        }
        refresh(owner, tab).await?;
        message(cmd["success"].as_str().unwrap_or_default(), true)?;
        if cmd["event"].is_string()
            && let Ok(menu) = fragment("/account-menu", "[data-menu]").await
        {
            load_cursor(&menu)?;
            for old in elements("#bar [data-menu]") {
                old.replace_with_with_node_1(&menu.clone_node_with_deep(true)?)?;
            }
        }
        break;
    }
    Ok(())
}
fn click(button: Element) {
    let Some(root) = find("#shop") else { return };
    if root.has_attribute("aria-busy") {
        return;
    }
    let Some(action) = button.get_attribute("data-action") else {
        return;
    };
    if matches!(action.as_str(), "frames" | "cursors") {
        return select(&action);
    }
    let Some(tab) = button
        .closest("[data-catalog]")
        .ok()
        .flatten()
        .and_then(|v| v.get_attribute("data-catalog"))
    else {
        return;
    };
    let Some(owner) = root.get_attribute("data-owner") else {
        return;
    };
    if owner == "0" {
        return go("/login?callbackUrl=/shop");
    }
    let _ = root.set_attribute("aria-busy", "true");
    let _ = button.set_attribute("disabled", "");
    let old = button.text_content();
    button.set_text_content(Some("..."));
    spawn_local(async move {
        if act(&tab, &owner, action).await.is_err() {
            let _ = message("网络错误", false);
        }
        let _ = root.remove_attribute("aria-busy");
        let _ = button.remove_attribute("disabled");
        button.set_text_content(old.as_deref())
    })
}
fn fallback(img: &Element) {
    let _ = img.set_attribute("hidden", "");
    if let Some(next) = img.next_element_sibling() {
        let _ = next.remove_attribute("hidden");
    }
}
fn previews() {
    for el in elements("[data-preview]") {
        let img = el.unchecked_ref::<web_sys::HtmlImageElement>();
        if img.complete() && img.natural_width() == 0 {
            fallback(&el)
        }
    }
}
pub fn init() -> Result<(), JsValue> {
    if find("#shop").is_some() {
        previews();
        listen(&doc(), "click", |e| {
            if let Some(el) =
                target(&e).and_then(|v| v.closest("#shop [data-action]").ok().flatten())
            {
                click(el)
            }
        })?;
        let errors = Closure::<dyn FnMut(Event)>::new(|e| {
            if let Some(el) = target(&e).filter(|el| el.has_attribute("data-preview")) {
                fallback(&el)
            }
        });
        doc().add_event_listener_with_callback_and_bool(
            "error",
            errors.as_ref().unchecked_ref(),
            true,
        )?;
        errors.forget();
    }
    Ok(())
}
struct Follower {
    wrap: HtmlElement,
    image: Option<HtmlElement>,
    map: Value,
    cols: i32,
    rows: i32,
    fps: f64,
    x: f64,
    y: f64,
    tx: f64,
    ty: f64,
    dx: f64,
    easing: f64,
    moved: f64,
    wave: f64,
    last: f64,
    frame: (i32, i32),
}
thread_local! {
    static PET:RefCell<Option<Follower>>=const{RefCell::new(None)};
    static BOUND:Cell<bool>=const{Cell::new(false)};
    static LOOP:Closure<dyn FnMut(f64)>=Closure::new(draw);
}
fn schedule() {
    LOOP.with(|cb| {
        let _ = win().request_animation_frame(cb.as_ref().unchecked_ref());
    });
}
fn draw(now: f64) {
    PET.with_borrow_mut(|pet| {
        let Some(p) = pet else { return };
        if p.moved > 0. {
            let step = 1. - (1. - p.easing).powf(((now - p.last) * 0.06).clamp(0., 5.));
            p.x += (p.tx - p.x) * step;
            p.y += (p.ty - p.y) * step;
            let _ = p.wrap.style().set_property(
                "transform",
                &format!("translate3d({:.2}px,{:.2}px,0)", p.x + 24., p.y + 24.),
            );
            if let Some(img) = &p.image {
                let idle = now - p.moved;
                let state = if now < p.wave {
                    "waving"
                } else if idle > 1800. {
                    "waiting"
                } else if idle > 400. {
                    "idle"
                } else if p.dx > 1. {
                    "runRight"
                } else if p.dx < -1. {
                    "runLeft"
                } else {
                    "idle"
                };
                let row = p.map[state]
                    .as_i64()
                    .or(p.map["idle"].as_i64())
                    .unwrap_or(0)
                    .clamp(0, i64::from(p.rows - 1)) as i32;
                let col = ((now * p.fps / 1000.) as i64 % i64::from(p.cols)) as i32;
                if (col, row) != p.frame {
                    let _ = img.style().set_property(
                        "transform",
                        &format!(
                            "translate({}%,{}%)",
                            -100. * f64::from(col) / f64::from(p.cols),
                            -100. * f64::from(row) / f64::from(p.rows)
                        ),
                    );
                    p.frame = (col, row)
                }
            }
        }
        p.last = now;
        schedule()
    })
}
pub fn load_cursor(menu: &Element) -> Result<(), JsValue> {
    let running = PET
        .with_borrow_mut(|p| p.take())
        .map(|p| p.wrap.remove())
        .is_some();
    let Some(raw) = menu.get_attribute("data-cursor") else {
        return Ok(());
    };
    if !win()
        .match_media("(pointer:fine) and (prefers-reduced-motion:no-preference)")?
        .is_some_and(|m| m.matches())
    {
        return Ok(());
    }
    let v: Value = serde_json::from_str(&raw).map_err(|_| "cursor")?;
    let h = v["scale"].as_f64().unwrap_or(56.).clamp(8., 256.);
    let w = (h * v["frame_width"].as_f64().unwrap_or(1.)
        / v["frame_height"].as_f64().unwrap_or(1.).max(1.))
    .round()
    .clamp(1., 512.);
    let wrap = doc().create_element("div")?.dyn_into::<HtmlElement>()?;
    wrap.set_id("cursor-effect");
    wrap.set_attribute("aria-hidden", "true")?;
    wrap.set_attribute("style",&format!("position:fixed;pointer-events:none;top:0;left:0;z-index:40;overflow:hidden;width:{w}px;height:{h}px;transform:translate(-600px,-600px);will-change:transform"))?;
    let cols = v["cols"].as_i64().unwrap_or(1).clamp(1, 128) as i32;
    let rows = v["rows"].as_i64().unwrap_or(1).clamp(1, 128) as i32;
    let url = |key: &str| {
        v[key]
            .as_str()
            .filter(|url| url.starts_with("https://") || url.starts_with("/cursor-effects/"))
    };
    let sprite = url("sprite_url");
    let mut image = None;
    if let Some(src) = sprite.or_else(|| url("poster_url")) {
        let img = doc().create_element("img")?.dyn_into::<HtmlElement>()?;
        img.set_attribute("src", src)?;
        img.set_attribute("alt", "")?;
        wrap.append_child(&img)?;
        if sprite.is_some() && v["render_type"] != "gif" {
            img.set_attribute(
                "style",
                &format!(
                    "max-width:none;width:{}%;height:{}%;will-change:transform",
                    cols * 100,
                    rows * 100
                ),
            )?;
            image = Some(img);
        } else {
            img.set_attribute("style", "width:100%;height:100%;object-fit:contain")?;
        }
    } else {
        wrap.set_text_content(v["emoji"].as_str());
        wrap.style()
            .set_property("font-size", &format!("{}px", h * 0.85))?;
        wrap.style().set_property("line-height", "1")?;
    }
    doc().body().ok_or("body")?.append_child(&wrap)?;
    let map = serde_json::from_str(v["state_map"].as_str().unwrap_or("{}")).unwrap_or_default();
    PET.with_borrow_mut(|p| {
        *p = Some(Follower {
            wrap,
            image,
            map,
            cols,
            rows,
            fps: v["fps"].as_f64().unwrap_or(10.).clamp(1., 60.),
            easing: v["follow_easing"].as_f64().unwrap_or(0.12).clamp(0.01, 1.),
            x: 0.,
            y: 0.,
            tx: 0.,
            ty: 0.,
            dx: 0.,
            moved: 0.,
            wave: 0.,
            last: 0.,
            frame: (-1, -1),
        })
    });
    if !BOUND.replace(true) {
        listen(&doc(), "mousemove", |e| {
            if let Some(m) = e.dyn_ref::<MouseEvent>() {
                PET.with_borrow_mut(|p| {
                    if let Some(p) = p {
                        let x = f64::from(m.client_x());
                        let y = f64::from(m.client_y());
                        if p.moved == 0. {
                            p.x = x;
                            p.y = y
                        }
                        if (x - p.tx).abs() > 1. {
                            p.dx = x - p.tx
                        }
                        p.tx = x;
                        p.ty = y;
                        p.moved = e.time_stamp();
                    }
                })
            }
        })?;
        listen(&doc(), "click", |e| {
            PET.with_borrow_mut(|p| {
                if let Some(p) = p {
                    p.wave = e.time_stamp() + 1400.
                }
            })
        })?;
    }
    if !running {
        schedule()
    }
    Ok(())
}
