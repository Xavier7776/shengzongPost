//! Interactive polish & visual effects: 3D glare cards, split compare blocks,
//! secondary action sparks, form error shake, blur swaps, ASCII banner, and Bayer dither.
use super::*;
use std::{cell::RefCell, f64::consts::TAU};
use web_sys::{CanvasRenderingContext2d as Ctx, HtmlCanvasElement as Canvas};

pub fn reduced_motion() -> bool {
    win()
        .match_media("(prefers-reduced-motion: reduce)")
        .ok()
        .flatten()
        .is_some_and(|m| m.matches())
}

pub fn spark(el: &Element) {
    if reduced_motion() {
        return;
    }
    let _ = el.class_list().add_1("ms-spark-host");
    let mut created = Vec::with_capacity(8);
    for i in 0..8 {
        let Ok(dot) = doc().create_element("span") else {
            continue;
        };
        dot.set_class_name("ms-spark");
        let _ = dot.set_attribute("aria-hidden", "true");
        let angle = i as f64 * TAU / 8.0;
        let dist = 22.0 + (i % 2) as f64 * 10.0;
        let sx = (angle.cos() * dist).round();
        let sy = (angle.sin() * dist).round();
        let _ = dot.set_attribute("style", &format!("--sx:{sx}px;--sy:{sy}px"));
        if el.append_child(&dot).is_ok() {
            created.push(dot);
        }
    }
    if created.is_empty() {
        return;
    }
    let clear = Closure::once_into_js(move || {
        for dot in created {
            dot.remove();
        }
    });
    let _ =
        win().set_timeout_with_callback_and_timeout_and_arguments_0(clear.unchecked_ref(), 520);
}

pub fn shake(el: &Element) {
    if reduced_motion() {
        return;
    }
    let list = el.class_list();
    let _ = list.remove_1("ms-shake");
    let _ = el.client_width();
    let _ = list.add_1("ms-shake");
}

pub fn blur_swap(el: &Element) {
    if reduced_motion() {
        return;
    }
    let list = el.class_list();
    let _ = list.remove_1("ms-blur-swap");
    let _ = el.client_width();
    let _ = list.add_1("ms-blur-swap");
}

fn init_cards() -> Result<(), JsValue> {
    for el in elements("[data-card]") {
        let item = el.clone();
        listen(&el, "mousemove", move |e| {
            if reduced_motion() {
                return;
            }
            let Some(mouse) = e.dyn_ref::<web_sys::MouseEvent>() else {
                return;
            };
            let rect = item.get_bounding_client_rect();
            let w = rect.width().max(1.0);
            let h = rect.height().max(1.0);
            let px = ((mouse.client_x() as f64 - rect.left()) / w).clamp(0.0, 1.0);
            let py = ((mouse.client_y() as f64 - rect.top()) / h).clamp(0.0, 1.0);
            let rx = (0.5 - py) * 10.0;
            let ry = (px - 0.5) * 10.0;
            let style = format!(
                "transform:perspective(1000px) rotateX({rx:.2}deg) rotateY({ry:.2}deg) \
                 scale3d(1.015,1.015,1);box-shadow:0 18px 36px -12px rgba(15,23,42,0.12);\
                 --mx:{:.1}%;--my:{:.1}%;--glare:1",
                px * 100.0,
                py * 100.0
            );
            let _ = item.set_attribute("style", &style);
        })?;
        let item = el.clone();
        listen(&el, "mouseleave", move |_| {
            let _ = item.remove_attribute("style");
        })?;
    }
    Ok(())
}

fn init_compare() -> Result<(), JsValue> {
    for root in elements("[data-compare]") {
        if root.class_list().contains("ms-compare") {
            continue;
        }
        let Ok(nodes) = root.query_selector_all("img") else {
            continue;
        };
        if nodes.length() < 2 {
            continue;
        }
        let (Some(first), Some(second)) = (
            nodes.get(0).and_then(|n| n.dyn_into::<Element>().ok()),
            nodes.get(1).and_then(|n| n.dyn_into::<Element>().ok()),
        ) else {
            continue;
        };
        let before = root.get_attribute("data-before").unwrap_or_default();
        let after = root.get_attribute("data-after").unwrap_or_default();
        let _ = root.class_list().add_1("ms-compare");
        let _ = root.set_attribute("style", "--split:50%");
        root.set_inner_html("");

        let _ = second.class_list().add_1("ms-compare-base");
        let _ = root.append_child(&second);

        let top = doc().create_element("div")?;
        top.set_class_name("ms-compare-top");
        let _ = top.append_child(&first);
        let _ = root.append_child(&top);

        let divider = doc().create_element("div")?;
        divider.set_class_name("ms-compare-line");
        let _ = divider.set_attribute("aria-hidden", "true");
        let _ = root.append_child(&divider);

        if !before.is_empty() {
            let badge = doc().create_element("span")?;
            badge.set_class_name("ms-compare-badge ms-compare-badge-left");
            badge.set_text_content(Some(&before));
            let _ = root.append_child(&badge);
        }
        if !after.is_empty() {
            let badge = doc().create_element("span")?;
            badge.set_class_name("ms-compare-badge ms-compare-badge-right");
            badge.set_text_content(Some(&after));
            let _ = root.append_child(&badge);
        }

        let range = doc()
            .create_element("input")?
            .dyn_into::<HtmlInputElement>()?;
        range.set_type("range");
        range.set_min("0");
        range.set_max("100");
        range.set_value("50");
        range.set_class_name("ms-compare-range");
        let _ = range.set_attribute("aria-label", "前后对比滑块");
        let host = root.clone();
        let slider = range.clone();
        listen(&range, "input", move |_| {
            let val = slider.value();
            let _ = host.set_attribute("style", &format!("--split:{val}%"));
        })?;
        let _ = root.append_child(&range);
    }
    Ok(())
}

fn prepare_canvas(canvas: &Canvas) -> Option<(Ctx, f64, f64)> {
    let w = canvas.client_width().max(1) as f64;
    let h = canvas.client_height().max(1) as f64;
    let dpr = win().device_pixel_ratio().clamp(1.0, 2.0);
    let pw = (w * dpr).round() as u32;
    let ph = (h * dpr).round() as u32;
    if canvas.width() != pw || canvas.height() != ph {
        canvas.set_width(pw);
        canvas.set_height(ph);
    }
    let ctx = canvas.get_context("2d").ok()??.dyn_into::<Ctx>().ok()?;
    let _ = ctx.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
    ctx.clear_rect(0.0, 0.0, w, h);
    Some((ctx, w, h))
}

struct AsciiState {
    canvas: Canvas,
    visible: bool,
    busy: bool,
    wave: bool,
    last_ms: f64,
    time_s: f64,
}

thread_local! {
    static ASCII: RefCell<Option<AsciiState>> = const { RefCell::new(None) };
    static ASCII_FRAME: Closure<dyn FnMut()> = Closure::new(ascii_tick);
}

fn ascii_draw(canvas: &Canvas, t: f64, wave: bool) {
    let Some((ctx, w, h)) = prepare_canvas(canvas) else {
        return;
    };
    const COLS: usize = 68;
    const ROWS: usize = 16;
    const RAMP: &[u8] = b"@%#*+=-:. ";
    let mut chars = vec![b' '; COLS * ROWS];
    if wave {
        for y in 0..ROWS {
            for x in 0..COLS {
                let d = ((x as f64 * 0.45 - 15.0).hypot(y as f64 - 7.5)) * 0.85 - t * 2.8;
                let idx = (4.5 + 4.5 * d.sin()).clamp(0.0, 9.0) as usize;
                chars[y * COLS + x] = RAMP[idx];
            }
        }
    } else {
        let mut depth = vec![-9.0f64; COLS * ROWS];
        let a = 0.72 + t * 0.7;
        let b = t * 0.45;
        for i in 0..96 {
            let u = TAU * i as f64 / 96.0;
            let (su, cu) = u.sin_cos();
            for j in 0..36 {
                let v = TAU * j as f64 / 36.0;
                let (sv, cv) = v.sin_cos();
                let r = 1.65 + 0.72 * cv;
                let x = r * cu;
                let y = r * su;
                let z = 0.72 * sv;
                let yr = y * a.cos() - z * a.sin();
                let zr = z * a.cos() + y * a.sin();
                let col =
                    (COLS as f64 * 0.5 + 9.2 * (x * b.cos() - yr * b.sin())).round() as isize;
                let row =
                    (ROWS as f64 * 0.5 + 2.9 * (x * b.sin() + yr * b.cos())).round() as isize;
                if col < 0 || row < 0 || col >= COLS as isize || row >= ROWS as isize {
                    continue;
                }
                let k = row as usize * COLS + col as usize;
                if zr <= depth[k] {
                    continue;
                }
                depth[k] = zr;
                let light = cv * (su * a.sin() - 0.55 * cu) + sv * a.cos();
                let idx = ((0.5 - 0.42 * light).clamp(0.0, 0.92) * 9.0) as usize;
                chars[k] = RAMP[idx];
            }
        }
    }
    let font_px = (w / 42.0).min(h / 18.0).clamp(7.0, 11.5);
    let line_h = font_px * 1.15;
    let start_y = (h - ROWS as f64 * line_h) * 0.5 + font_px;
    ctx.set_font(&format!(
        "{font_px:.1}px ui-monospace, 'DM Mono', Consolas, monospace"
    ));
    ctx.set_fill_style_str(if wave { "#38bdf8" } else { "#b6ff3b" });
    for row in 0..ROWS {
        let start = row * COLS;
        if let Ok(line) = std::str::from_utf8(&chars[start..start + COLS]) {
            let _ = ctx.fill_text(line, w * 0.03, start_y + row as f64 * line_h);
        }
    }
}

fn ascii_schedule() {
    ASCII.with_borrow_mut(|slot| {
        if let Some(s) = slot {
            if !s.visible || s.busy || doc().hidden() {
                return;
            }
            s.busy = true;
            ASCII_FRAME.with(|f| {
                let _ = win().request_animation_frame(f.as_ref().unchecked_ref());
            });
        }
    });
}

fn ascii_tick() {
    let again = ASCII.with_borrow_mut(|slot| {
        let Some(s) = slot else { return false };
        s.busy = false;
        if !s.visible || doc().hidden() {
            return false;
        }
        let now = win().performance().map_or(0.0, |p| p.now());
        if s.last_ms == 0.0 || now - s.last_ms >= 41.0 {
            if s.last_ms > 0.0 {
                s.time_s += ((now - s.last_ms) / 1000.0).min(0.05);
            }
            s.last_ms = now;
            ascii_draw(&s.canvas, s.time_s, s.wave);
        }
        !reduced_motion()
    });
    if again {
        ascii_schedule();
    }
}

fn init_ascii() -> Result<(), JsValue> {
    let Some(el) = find("[data-ascii-canvas]") else {
        return Ok(());
    };
    let Ok(canvas) = el.dyn_into::<Canvas>() else {
        return Ok(());
    };
    ascii_draw(&canvas, 0.35, false);
    ASCII.replace(Some(AsciiState {
        canvas: canvas.clone(),
        visible: false,
        busy: false,
        wave: false,
        last_ms: 0.0,
        time_s: 0.35,
    }));
    listen(&canvas, "click", |_| {
        ASCII.with_borrow_mut(|slot| {
            if let Some(s) = slot {
                s.wave = !s.wave;
                ascii_draw(&s.canvas, s.time_s, s.wave);
            }
        });
    })?;
    let obs_cb = Closure::<dyn FnMut(js_sys::Array)>::new(|entries: js_sys::Array| {
        if let Ok(entry) = entries
            .get(0)
            .dyn_into::<web_sys::IntersectionObserverEntry>()
        {
            let show = entry.is_intersecting();
            ASCII.with_borrow_mut(|slot| {
                if let Some(s) = slot {
                    s.visible = show;
                    s.last_ms = 0.0;
                }
            });
            if show {
                ascii_schedule();
            }
        }
    });
    let observer = web_sys::IntersectionObserver::new(obs_cb.as_ref().unchecked_ref())?;
    observer.observe(&canvas);
    obs_cb.forget();
    listen(&doc(), "visibilitychange", |_| ascii_schedule())?;
    Ok(())
}

struct Dot {
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
    vx: f64,
    vy: f64,
}

struct DitherState {
    canvas: Canvas,
    dots: Vec<Dot>,
    mouse: Option<(f64, f64)>,
    burst: bool,
    visible: bool,
    busy: bool,
}

thread_local! {
    static DITHER: RefCell<Option<DitherState>> = const { RefCell::new(None) };
    static DITHER_FRAME: Closure<dyn FnMut()> = Closure::new(dither_tick);
}

fn build_dither_dots() -> Vec<Dot> {
    const BAYER: [f64; 16] = [
        0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0,
    ];
    let mut dots = Vec::new();
    for y in -24..=24 {
        for x in -48..=48 {
            let fx = x as f64;
            let fy = y as f64;
            let r = fx.hypot(fy);
            let a = fy.atan2(fx);
            let hole = (fx - 2.5).hypot(fy + 2.0) < 9.5;
            let ink = if hole {
                0.02
            } else if r < 12.5 {
                0.96
            } else {
                ((12.5 - r) / 7.2).exp()
                    * (0.72 + 0.2 * (14.0 * a).sin() + 0.14 * (25.0 * a).cos())
            };
            let threshold = (BAYER[((y & 3) * 4 + (x & 3)) as usize] + 0.5) / 16.0;
            if ink > threshold {
                dots.push(Dot {
                    x: fx * 4.2,
                    y: fy * 3.4,
                    dx: 0.0,
                    dy: 0.0,
                    vx: 0.0,
                    vy: 0.0,
                });
            }
        }
    }
    dots
}

fn dither_draw(s: &DitherState) {
    let Some((ctx, w, h)) = prepare_canvas(&s.canvas) else {
        return;
    };
    let dpr = win().device_pixel_ratio().clamp(1.0, 2.0);
    let scale = (h / 180.0).min(w / 420.0).max(0.5);
    let _ = ctx.set_transform(
        scale * dpr,
        0.0,
        0.0,
        scale * dpr,
        w * 0.5 * dpr,
        h * 0.5 * dpr,
    );
    ctx.set_fill_style_str("#18181b");
    for d in &s.dots {
        let off = if reduced_motion() && s.burst {
            (d.x * d.y).sin() * 14.0
        } else {
            0.0
        };
        ctx.fill_rect(d.x + d.dx + off - 1.1, d.y + d.dy - 1.1, 2.2, 2.2);
    }
}

fn dither_schedule() {
    DITHER.with_borrow_mut(|slot| {
        if let Some(s) = slot {
            if !s.visible || s.busy || doc().hidden() {
                return;
            }
            s.busy = true;
            DITHER_FRAME.with(|f| {
                let _ = win().request_animation_frame(f.as_ref().unchecked_ref());
            });
        }
    });
}

fn dither_tick() {
    let again = DITHER.with_borrow_mut(|slot| {
        let Some(s) = slot else { return false };
        s.busy = false;
        if !s.visible || doc().hidden() {
            return false;
        }
        let mut active = s.mouse.is_some();
        if !reduced_motion() {
            for d in &mut s.dots {
                if let Some((mx, my)) = s.mouse {
                    let u = d.x + d.dx - mx;
                    let v = d.y + d.dy - my;
                    let r = u.hypot(v).max(1.0);
                    if r < 42.0 {
                        let f = (42.0 - r) * 0.25 / r;
                        d.vx += u * f;
                        d.vy += v * f;
                    }
                }
                d.vx = (d.vx - d.dx * 0.08) * 0.82;
                d.vy = (d.vy - d.dy * 0.08) * 0.82;
                d.dx += d.vx;
                d.dy += d.vy;
                if d.dx.abs() > 0.08
                    || d.dy.abs() > 0.08
                    || d.vx.abs() > 0.08
                    || d.vy.abs() > 0.08
                {
                    active = true;
                }
            }
        }
        dither_draw(s);
        active && !reduced_motion()
    });
    if again {
        dither_schedule();
    }
}

fn init_dither() -> Result<(), JsValue> {
    let Some(el) = find("[data-dither-canvas]") else {
        return Ok(());
    };
    let Ok(canvas) = el.dyn_into::<Canvas>() else {
        return Ok(());
    };
    let state = DitherState {
        canvas: canvas.clone(),
        dots: build_dither_dots(),
        mouse: None,
        burst: false,
        visible: false,
        busy: false,
    };
    dither_draw(&state);
    DITHER.replace(Some(state));

    let area = canvas.clone();
    listen(&canvas, "mousemove", move |e| {
        let Some(m) = e.dyn_ref::<web_sys::MouseEvent>() else {
            return;
        };
        let r = area.get_bounding_client_rect();
        let scale = (r.height() / 180.0).min(r.width() / 420.0).max(0.5);
        let mx = (m.client_x() as f64 - r.left() - r.width() * 0.5) / scale;
        let my = (m.client_y() as f64 - r.top() - r.height() * 0.5) / scale;
        DITHER.with_borrow_mut(|slot| {
            if let Some(s) = slot {
                s.mouse = Some((mx, my));
            }
        });
        dither_schedule();
    })?;
    listen(&canvas, "mouseleave", |_| {
        DITHER.with_borrow_mut(|slot| {
            if let Some(s) = slot {
                s.mouse = None;
            }
        });
        dither_schedule();
    })?;
    listen(&canvas, "click", |_| {
        DITHER.with_borrow_mut(|slot| {
            if let Some(s) = slot {
                s.burst = !s.burst;
                let n = s.dots.len() as f64;
                for (i, d) in s.dots.iter_mut().enumerate() {
                    let a = (i as f64 / n) * TAU * 13.0;
                    let spd = if s.burst {
                        10.0 + ((i * 37) % 19) as f64
                    } else {
                        -4.0
                    };
                    if s.burst {
                        d.vx += a.cos() * spd;
                        d.vy += a.sin() * spd;
                    } else {
                        d.vx -= d.dx * 0.25;
                        d.vy -= d.dy * 0.25;
                    }
                }
                dither_draw(s);
            }
        });
        dither_schedule();
    })?;
    let obs_cb = Closure::<dyn FnMut(js_sys::Array)>::new(|entries: js_sys::Array| {
        if let Ok(entry) = entries
            .get(0)
            .dyn_into::<web_sys::IntersectionObserverEntry>()
        {
            let show = entry.is_intersecting();
            DITHER.with_borrow_mut(|slot| {
                if let Some(s) = slot {
                    s.visible = show;
                }
            });
            if show {
                dither_schedule();
            }
        }
    });
    let observer = web_sys::IntersectionObserver::new(obs_cb.as_ref().unchecked_ref())?;
    observer.observe(&canvas);
    obs_cb.forget();
    listen(&doc(), "visibilitychange", |_| dither_schedule())?;
    Ok(())
}

pub fn init() -> Result<(), JsValue> {
    init_cards()?;
    init_compare()?;
    init_ascii()?;
    init_dither()?;
    Ok(())
}
