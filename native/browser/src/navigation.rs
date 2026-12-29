//! Shared header, modal drawer and pointer feedback.
use super::*;
use js_sys::{Array, Function, Object, Promise, Reflect};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::MouseEvent;

thread_local! {
    static LAST: Cell<f64> = const { Cell::new(0.) };
    static PENDING: Cell<bool> = const { Cell::new(false) };
    static UPDATE: Closure<dyn FnMut()> = Closure::new(|| {
        PENDING.set(false);
        LAST.with(scroll);
    });
    static POINTER: Cell<Option<(i32,i32)>> = const {Cell::new(None)};
    static PAINT: Closure<dyn FnMut()> = Closure::new(|| {
        if let Some((x,y))=POINTER.take() && let Some(glow)=find("#pointer-glow") {
            let _=glow.set_attribute("style",&format!("transform:translate3d({}px,{}px,0)",x-300,y-300));
            let _=glow.remove_attribute("hidden");
        }
    });
}

fn update(_: Event) {
    if !PENDING.replace(true) {
        UPDATE.with(|f| {
            let _ = win().request_animation_frame(f.as_ref().unchecked_ref());
        });
    }
}
fn reveal(_: Event) {
    if let Some(bar) = find("#bar") {
        let _ = bar
            .class_list()
            .replace("-translate-y-full", "translate-y-0");
    }
}
fn glow() -> Result<(), JsValue> {
    if find("#pointer-glow").is_none() {
        return Ok(());
    }
    let Some(query) =
        win().match_media("(pointer: fine) and (prefers-reduced-motion: no-preference)")?
    else {
        return Ok(());
    };
    let hide = |_: Event| {
        POINTER.set(None);
        show("#pointer-glow", false)
    };
    listen(&query, "change", hide)?;
    listen(
        &doc().document_element().ok_or("html")?.into(),
        "mouseleave",
        hide,
    )?;
    listen(&win(), "mousemove", move |event| {
        if query.matches()
            && let Some(m) = event.dyn_ref::<MouseEvent>()
            && POINTER
                .replace(Some((m.client_x(), m.client_y())))
                .is_none()
        {
            PAINT.with(|f| {
                let _ = win().request_animation_frame(f.as_ref().unchecked_ref());
            });
        }
    })
}

// web-sys marks Element.getAnimations as unstable. Keep the native modal
// and focus trap in place until the panel and its backdrop have both exited.
fn finished(d: &HtmlDialogElement) -> Result<Promise, JsValue> {
    let options = Object::new();
    Reflect::set(&options, &"subtree".into(), &JsValue::TRUE)?;
    let get = Reflect::get(d, &"getAnimations".into())?.dyn_into::<Function>()?;
    let animations = Array::from(&get.call1(d, &options)?);
    let promises = Array::new();
    for animation in animations.iter() {
        promises.push(&Reflect::get(&animation, &"finished".into())?);
    }
    Ok(Promise::all_settled(&promises))
}
pub fn close() {
    let Some(d) = drawer() else { return };
    if !d.open() || d.has_attribute("data-closing") {
        return;
    }
    let _ = d.set_attribute("data-closing", "");
    let wait = finished(&d);
    spawn_local(async move {
        if let Ok(wait) = wait {
            let _ = JsFuture::from(wait).await;
        }
        if d.is_connected() && d.has_attribute("data-closing") {
            d.close();
            let _ = d.remove_attribute("data-closing");
        }
    });
}
pub fn init() -> Result<(), JsValue> {
    let Some(bar) = find("#bar") else {
        return glow();
    };
    listen(&bar, "mouseenter", reveal)?;
    listen(&bar, "focusin", reveal)?;
    if let Some(logo) = find("#bar img[alt=MindStack]") {
        let swing = Closure::once_into_js(move || {
            let _ = logo.class_list().add_1("logo-swing");
            let end = Closure::once_into_js(move || {
                let _ = logo.class_list().remove_1("logo-swing");
            });
            let _ = win()
                .set_timeout_with_callback_and_timeout_and_arguments_0(end.unchecked_ref(), 700);
        });
        win().request_animation_frame(swing.unchecked_ref())?;
    }
    if let Some(d) = drawer() {
        listen(&d, "cancel", |e| {
            if e.cancelable() {
                e.prevent_default();
                close();
            }
        })?;
        listen(&d, "close", |_| {
            if let Some(b) = find("[data-action=menu]") {
                let _ = b.set_attribute("aria-expanded", "false");
            }
            LAST.with(scroll);
        })?;
        listen(&d, "click", |e| {
            if target(&e)
                .and_then(|t| t.closest("a").ok().flatten())
                .is_some()
                && let Some(d) = drawer()
            {
                d.close()
            }
        })?;
        if let Some(desktop) = win().match_media("(min-width: 768px)")? {
            listen(&desktop.clone(), "change", move |_| {
                if desktop.matches() {
                    close()
                }
            })?;
        }
        if !Reflect::has(&d, &"closedBy".into())? {
            let outside = |event: &Event| {
                event.dyn_ref::<MouseEvent>().is_some_and(|m| {
                    let Some(d) = drawer() else { return false };
                    let r = d.get_bounding_client_rect();
                    let (x, y) = (m.client_x() as f64, m.client_y() as f64);
                    x < r.left() || x > r.right() || y < r.top() || y > r.bottom()
                })
            };
            let down = std::rc::Rc::new(Cell::new(false));
            let pressed = down.clone();
            listen(&d, "pointerdown", move |e| pressed.set(outside(&e)))?;
            listen(&d, "pointerup", move |e| {
                if down.replace(false) && outside(&e) {
                    close()
                }
            })?;
        }
    }
    LAST.set(win().scroll_y().unwrap_or_default());
    LAST.with(scroll);
    listen(&win(), "scroll", update)?;
    listen(&win(), "resize", update)?;
    glow()
}
