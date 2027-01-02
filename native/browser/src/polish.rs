//! Interactive polish & visual effects: 3D glare cards, split compare blocks,
//! secondary action sparks, form error shake, blur swaps, ASCII banner, and Bayer dither.
use super::*;
use std::{cell::RefCell, f64::consts::TAU};
use web_sys::{CanvasRenderingContext2d as Ctx, HtmlCanvasElement as Canvas};

fn is_home() -> bool {
    doc()
        .document_element()
        .is_some_and(|el| el.has_attribute("data-home"))
}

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
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(clear.unchecked_ref(), 520);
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
                let col = (COLS as f64 * 0.5 + 9.2 * (x * b.cos() - yr * b.sin())).round() as isize;
                let row = (ROWS as f64 * 0.5 + 2.9 * (x * b.sin() + yr * b.cos())).round() as isize;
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
    ctx.set_fill_style_str(if wave {
        "#38bdf8"
    } else if is_home() {
        sculpt_accent()
    } else {
        "#b6ff3b"
    });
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
                ((12.5 - r) / 7.2).exp() * (0.72 + 0.2 * (14.0 * a).sin() + 0.14 * (25.0 * a).cos())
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
    ctx.set_fill_style_str(if is_home() { "#e4e4e7" } else { "#18181b" });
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
                if d.dx.abs() > 0.08 || d.dy.abs() > 0.08 || d.vx.abs() > 0.08 || d.vy.abs() > 0.08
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

struct SculptState {
    canvas: Canvas,
    rings: Vec<Vec<[f64; 3]>>,
    variant: usize,
    angle: f64,
    grab: Option<f64>,
    visible: bool,
    busy: bool,
    last_ms: f64,
    time_s: f64,
}

thread_local! {
    static SCULPT: RefCell<Option<SculptState>> = const { RefCell::new(None) };
    static SCULPT_FRAME: Closure<dyn FnMut()> = Closure::new(sculpt_tick);
}

fn sculpt_accent() -> &'static str {
    let key = doc()
        .document_element()
        .and_then(|el| el.get_attribute("data-home-accent"))
        .unwrap_or_default();
    match key.as_str() {
        "cobalt" => "#38bdf8",
        "crimson" => "#ff4d2e",
        "gold" => "#c9a25e",
        _ => "#b6ff3b",
    }
}

fn sculpt_cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn sculpt_norm(v: [f64; 3]) -> [f64; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
    [v[0] / len, v[1] / len, v[2] / len]
}

fn sculpt_curve(variant: usize, t: f64) -> [f64; 3] {
    match variant {
        1 => {
            let r = 2.2 + 0.52 * (7.0 * t).cos();
            [r * t.cos(), r * t.sin(), 1.14 * (7.0 * t).sin()]
        }
        2 => [2.85 * t.cos(), 1.9 * (2.0 * t).sin(), 1.26 * t.sin()],
        _ => [
            t.sin() + 2.0 * (2.0 * t).sin(),
            t.cos() - 2.0 * (2.0 * t).cos(),
            -1.16 * (3.0 * t).sin(),
        ],
    }
}

fn build_sculpt_rings(variant: usize) -> Vec<Vec<[f64; 3]>> {
    const RING_COUNT: usize = 220;
    const SEGS: usize = 36;
    let base_r = match variant {
        1 => 0.68,
        2 => 0.88,
        _ => 0.82,
    };
    let mut rings = Vec::with_capacity(RING_COUNT);
    for i in 0..RING_COUNT {
        let t = i as f64 * TAU / RING_COUNT as f64;
        let p = sculpt_curve(variant, t);
        let q = sculpt_curve(variant, t + 0.001);
        let tangent = sculpt_norm([q[0] - p[0], q[1] - p[1], q[2] - p[2]]);
        let u = sculpt_norm(sculpt_cross(tangent, [0.0, 0.0, 1.0]));
        let v = sculpt_cross(tangent, u);
        let r = base_r * (1.0 + 0.13 * (3.0 * t).cos());
        let mut ring = Vec::with_capacity(SEGS);
        for j in 0..SEGS {
            let a = j as f64 * TAU / SEGS as f64;
            let (sa, ca) = a.sin_cos();
            ring.push([
                p[0] + r * (ca * u[0] + sa * v[0]),
                p[1] + r * (ca * u[1] + sa * v[1]),
                p[2] + r * (ca * u[2] + sa * v[2]),
            ]);
        }
        rings.push(ring);
    }
    rings
}

fn sculpt_label(variant: usize) {
    let names = ["TREFOIL KNOT", "TOROIDAL COIL", "LISSAJOUS"];
    if let Some(el) = find("[data-sculpt-label]") {
        el.set_inner_html(&format!("<b>FIG. 0{}</b>  {}", variant + 1, names[variant]));
    }
}

fn sculpt_draw(s: &SculptState) {
    let Some((ctx, w, h)) = prepare_canvas(&s.canvas) else {
        return;
    };
    let a = -0.47 + s.angle + 0.22 * (s.time_s * 0.43).sin();
    let b = -0.38 + 0.2 * (s.time_s * 0.32).cos();
    let spin = -0.34 + s.time_s * 0.048;
    let (sa, ca) = a.sin_cos();
    let (sb, cb) = b.sin_cos();
    let (ss, cs) = spin.sin_cos();
    let mut x0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y0 = f64::INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    let mut projected: Vec<(f64, Vec<[f64; 2]>)> = Vec::with_capacity(s.rings.len());
    for ring in &s.rings {
        let mut depth = 0.0;
        let mut pts = Vec::with_capacity(ring.len());
        for &[x, y, z] in ring {
            let rx = x * ca + z * sa;
            let rz = z * ca - x * sa;
            let ry = y * cb + rz * sb;
            let d = rz * cb - y * sb;
            let u = (rx * cs - ry * ss) * 1.14;
            let v = rx * ss + ry * cs;
            depth += d;
            x0 = x0.min(u);
            x1 = x1.max(u);
            y0 = y0.min(v);
            y1 = y1.max(v);
            pts.push([u, v]);
        }
        projected.push((depth / ring.len() as f64, pts));
    }
    let scale = (w * 0.9 / (x1 - x0).max(1e-3)).min(h * 0.88 / (y1 - y0).max(1e-3));
    let ox = (w - scale * (x1 + x0)) * 0.5;
    let oy = (h - scale * (y1 + y0)) * 0.5;
    projected.sort_by(|l, r| l.0.total_cmp(&r.0));
    ctx.set_fill_style_str("#09090b");
    ctx.set_stroke_style_str("#f8fafc");
    ctx.set_line_width(1.0);
    for (z, pts) in projected {
        ctx.begin_path();
        if let Some(first) = pts.first() {
            ctx.move_to(ox + first[0] * scale, oy + first[1] * scale);
        }
        for p in pts.iter().skip(1) {
            ctx.line_to(ox + p[0] * scale, oy + p[1] * scale);
        }
        ctx.close_path();
        ctx.set_global_alpha(1.0);
        ctx.fill();
        ctx.set_global_alpha((0.7 + z * 0.16).clamp(0.24, 1.0));
        ctx.stroke();
    }
    ctx.set_global_alpha(0.55);
    ctx.set_stroke_style_str(sculpt_accent());
    ctx.set_line_width(1.0);
    for cx in [w * 0.06, w * 0.94] {
        for cy in [h * 0.09, h * 0.91] {
            ctx.begin_path();
            ctx.move_to(cx - 5.0, cy);
            ctx.line_to(cx + 5.0, cy);
            ctx.move_to(cx, cy - 5.0);
            ctx.line_to(cx, cy + 5.0);
            ctx.stroke();
        }
    }
    ctx.set_global_alpha(1.0);
}

fn sculpt_schedule() {
    SCULPT.with_borrow_mut(|slot| {
        if let Some(s) = slot {
            if !s.visible || s.busy || doc().hidden() {
                return;
            }
            s.busy = true;
            SCULPT_FRAME.with(|f| {
                let _ = win().request_animation_frame(f.as_ref().unchecked_ref());
            });
        }
    });
}

fn sculpt_tick() {
    let again = SCULPT.with_borrow_mut(|slot| {
        let Some(s) = slot else { return false };
        s.busy = false;
        if !s.visible || doc().hidden() {
            return false;
        }
        let now = win().performance().map_or(0.0, |p| p.now());
        if s.last_ms == 0.0 || now - s.last_ms >= 33.0 {
            if s.last_ms > 0.0 {
                s.time_s += ((now - s.last_ms) / 1000.0).min(0.05);
            }
            s.last_ms = now;
            sculpt_draw(s);
        }
        !reduced_motion()
    });
    if again {
        sculpt_schedule();
    }
}

fn sculpt_shift(delta: usize) {
    SCULPT.with_borrow_mut(|slot| {
        if let Some(s) = slot {
            s.variant = (s.variant + delta) % 3;
            s.rings = build_sculpt_rings(s.variant);
            sculpt_label(s.variant);
            sculpt_draw(s);
        }
    });
}

fn init_hero_sculpt() -> Result<(), JsValue> {
    let Some(el) = find("[data-hero-sculpt]") else {
        return Ok(());
    };
    let Ok(canvas) = el.dyn_into::<Canvas>() else {
        return Ok(());
    };
    let state = SculptState {
        canvas: canvas.clone(),
        rings: build_sculpt_rings(0),
        variant: 0,
        angle: 0.0,
        grab: None,
        visible: true,
        busy: false,
        last_ms: 0.0,
        time_s: 0.0,
    };
    sculpt_label(0);
    sculpt_draw(&state);
    SCULPT.replace(Some(state));
    listen(&canvas, "pointerdown", |e| {
        if let Some(p) = e.dyn_ref::<web_sys::PointerEvent>() {
            SCULPT.with_borrow_mut(|slot| {
                if let Some(s) = slot {
                    s.grab = Some(p.client_x() as f64);
                }
            });
        }
    })?;
    listen(&doc(), "pointermove", |e| {
        if let Some(p) = e.dyn_ref::<web_sys::PointerEvent>() {
            SCULPT.with_borrow_mut(|slot| {
                if let Some(s) = slot
                    && let Some(prev) = s.grab
                {
                    let cur = p.client_x() as f64;
                    s.angle += (cur - prev) * 0.009;
                    s.grab = Some(cur);
                    if reduced_motion() {
                        sculpt_draw(s);
                    }
                }
            });
        }
    })?;
    listen(&doc(), "pointerup", |_| {
        SCULPT.with_borrow_mut(|slot| {
            if let Some(s) = slot {
                s.grab = None;
            }
        });
    })?;
    if let Some(prev) = find("[data-sculpt-prev]") {
        listen(&prev, "click", |_| sculpt_shift(2))?;
    }
    if let Some(next) = find("[data-sculpt-next]") {
        listen(&next, "click", |_| sculpt_shift(1))?;
    }
    let obs_cb = Closure::<dyn FnMut(js_sys::Array)>::new(|entries: js_sys::Array| {
        if let Ok(entry) = entries
            .get(0)
            .dyn_into::<web_sys::IntersectionObserverEntry>()
        {
            let show = entry.is_intersecting();
            SCULPT.with_borrow_mut(|slot| {
                if let Some(s) = slot {
                    s.visible = show;
                    s.last_ms = 0.0;
                }
            });
            if show {
                sculpt_schedule();
            }
        }
    });
    let observer = web_sys::IntersectionObserver::new(obs_cb.as_ref().unchecked_ref())?;
    observer.observe(&canvas);
    obs_cb.forget();
    listen(&win(), "resize", |_| {
        SCULPT.with_borrow(|slot| {
            if let Some(s) = slot {
                sculpt_draw(s);
            }
        });
    })?;
    listen(&doc(), "visibilitychange", |_| sculpt_schedule())?;
    sculpt_schedule();
    Ok(())
}

fn init_home_accent() -> Result<(), JsValue> {
    let buttons = elements("button[data-home-accent]");
    if buttons.is_empty() {
        return Ok(());
    }
    for btn in &buttons {
        let b = btn.clone();
        listen(btn, "click", move |_| {
            let key = b.get_attribute("data-home-accent").unwrap_or_default();
            let label = b.get_attribute("data-label").unwrap_or_default();
            if let Some(root) = doc().document_element() {
                let _ = root.set_attribute("data-home-accent", &key);
            }
            for item in elements("button[data-home-accent]") {
                let active = item.get_attribute("data-home-accent").as_deref() == Some(&key);
                let _ = item.set_attribute("aria-pressed", if active { "true" } else { "false" });
            }
            if let Some(out) = find("[data-accent-name]") {
                out.set_text_content(Some(&label));
            }
            SCULPT.with_borrow(|slot| {
                if let Some(s) = slot {
                    sculpt_draw(s);
                }
            });
            ASCII.with_borrow(|slot| {
                if let Some(s) = slot {
                    ascii_draw(&s.canvas, s.time_s, s.wave);
                }
            });
            RIPPLE.with_borrow(|slot| {
                if let Some(s) = slot {
                    ripple_draw(s);
                }
            });
            DITHER.with_borrow(|slot| {
                if let Some(s) = slot {
                    dither_draw(s);
                }
            });
        })?;
    }
    Ok(())
}

struct RippleWave {
    nx: f64,
    ny: f64,
    start: f64,
}

struct RippleState {
    canvas: Canvas,
    mouse: Option<(f64, f64)>,
    waves: Vec<RippleWave>,
    visible: bool,
    busy: bool,
    last_ms: f64,
    time_s: f64,
}

thread_local! {
    static RIPPLE: RefCell<Option<RippleState>> = const { RefCell::new(None) };
    static RIPPLE_FRAME: Closure<dyn FnMut()> = Closure::new(ripple_tick);
}

fn ripple_draw(s: &RippleState) {
    let Some((ctx, w, h)) = prepare_canvas(&s.canvas) else {
        return;
    };
    let accent = sculpt_accent();
    let step = 44.0;
    let cols = (w / step).floor() as usize;
    let rows = (h / step).floor() as usize;
    let ox = (w - (cols.saturating_sub(1) as f64) * step) * 0.5;
    let oy = (h - (rows.saturating_sub(1) as f64) * step) * 0.5;
    let reduce = reduced_motion();
    ctx.set_line_width(1.0);
    for r in 0..rows {
        for c in 0..cols {
            let mut x = ox + c as f64 * step;
            let mut y = oy + r as f64 * step;
            let mut energy = 0.0f64;
            if let Some((mx, my)) = s.mouse
                && !reduce
            {
                let dx = x - mx * w;
                let dy = y - my * h;
                let d = dx.hypot(dy).max(1.0);
                if d < 170.0 {
                    let f = 1.0 - d / 170.0;
                    x += dx / d * f * 10.0;
                    y += dy / d * f * 10.0;
                    energy = energy.max(f * 0.72);
                }
            }
            if !reduce {
                for wv in &s.waves {
                    let dx = x - wv.nx * w;
                    let dy = y - wv.ny * h;
                    let d = dx.hypot(dy).max(1.0);
                    let age = s.time_s - wv.start;
                    let diff = d - age * 280.0;
                    if diff.abs() < 76.0 {
                        let amp = (-age * 1.1).exp() * (1.0 - diff.abs() / 76.0);
                        let push = (diff * 0.11).sin() * amp * 8.0;
                        x += dx / d * push;
                        y += dy / d * push;
                        energy = energy.max(amp);
                    }
                }
            }
            let arm = 2.6 + energy * 5.2;
            if energy > 0.22 {
                ctx.set_stroke_style_str(accent);
                ctx.set_global_alpha(0.22 + energy * 0.56);
            } else {
                ctx.set_stroke_style_str("#ffffff");
                ctx.set_global_alpha(0.085);
            }
            ctx.begin_path();
            ctx.move_to(x - arm, y);
            ctx.line_to(x + arm, y);
            ctx.move_to(x, y - arm);
            ctx.line_to(x, y + arm);
            ctx.stroke();
        }
    }
    ctx.set_global_alpha(1.0);
}

fn ripple_schedule() {
    RIPPLE.with_borrow_mut(|slot| {
        if let Some(s) = slot {
            if !s.visible || s.busy || doc().hidden() {
                return;
            }
            s.busy = true;
            RIPPLE_FRAME.with(|f| {
                let _ = win().request_animation_frame(f.as_ref().unchecked_ref());
            });
        }
    });
}

fn ripple_tick() {
    let again = RIPPLE.with_borrow_mut(|slot| {
        let Some(s) = slot else { return false };
        s.busy = false;
        if !s.visible || doc().hidden() {
            return false;
        }
        let now = win().performance().map_or(0.0, |p| p.now());
        if s.last_ms == 0.0 || now - s.last_ms >= 33.0 {
            if s.last_ms > 0.0 {
                s.time_s += ((now - s.last_ms) / 1000.0).min(0.05);
            }
            s.last_ms = now;
            s.waves.retain(|wv| s.time_s - wv.start < 2.4);
            ripple_draw(s);
        }
        !reduced_motion()
    });
    if again {
        ripple_schedule();
    }
}

fn init_ripple_bg() -> Result<(), JsValue> {
    let Some(el) = find("canvas[data-ripple-bg]") else {
        return Ok(());
    };
    let Ok(canvas) = el.dyn_into::<Canvas>() else {
        return Ok(());
    };
    let state = RippleState {
        canvas: canvas.clone(),
        mouse: None,
        waves: Vec::new(),
        visible: true,
        busy: false,
        last_ms: 0.0,
        time_s: 0.0,
    };
    ripple_draw(&state);
    RIPPLE.replace(Some(state));
    if let Some(hero) = find(".ms-hero") {
        let area = hero.clone();
        listen(&hero, "mousemove", move |e| {
            let Some(m) = e.dyn_ref::<web_sys::MouseEvent>() else {
                return;
            };
            let r = area.get_bounding_client_rect();
            let nx = (m.client_x() as f64 - r.left()) / r.width().max(1.0);
            let ny = (m.client_y() as f64 - r.top()) / r.height().max(1.0);
            RIPPLE.with_borrow_mut(|slot| {
                if let Some(s) = slot {
                    s.mouse = Some((nx, ny));
                }
            });
        })?;
        listen(&hero, "mouseleave", |_| {
            RIPPLE.with_borrow_mut(|slot| {
                if let Some(s) = slot {
                    s.mouse = None;
                }
            });
        })?;
        let area = hero.clone();
        listen(&hero, "click", move |e| {
            if let Some(t) = target(&e)
                && t.closest("a,button,canvas[data-hero-sculpt]")
                    .ok()
                    .flatten()
                    .is_some()
            {
                return;
            }
            let Some(m) = e.dyn_ref::<web_sys::MouseEvent>() else {
                return;
            };
            let r = area.get_bounding_client_rect();
            let nx = (m.client_x() as f64 - r.left()) / r.width().max(1.0);
            let ny = (m.client_y() as f64 - r.top()) / r.height().max(1.0);
            RIPPLE.with_borrow_mut(|slot| {
                if let Some(s) = slot {
                    s.waves.push(RippleWave {
                        nx,
                        ny,
                        start: s.time_s,
                    });
                    if s.waves.len() > 5 {
                        s.waves.remove(0);
                    }
                }
            });
            ripple_schedule();
        })?;
    }
    let obs_cb = Closure::<dyn FnMut(js_sys::Array)>::new(|entries: js_sys::Array| {
        if let Ok(entry) = entries
            .get(0)
            .dyn_into::<web_sys::IntersectionObserverEntry>()
        {
            let show = entry.is_intersecting();
            RIPPLE.with_borrow_mut(|slot| {
                if let Some(s) = slot {
                    s.visible = show;
                    s.last_ms = 0.0;
                }
            });
            if show {
                ripple_schedule();
            }
        }
    });
    let observer = web_sys::IntersectionObserver::new(obs_cb.as_ref().unchecked_ref())?;
    observer.observe(&canvas);
    obs_cb.forget();
    listen(&win(), "resize", |_| {
        RIPPLE.with_borrow(|slot| {
            if let Some(s) = slot {
                ripple_draw(s);
            }
        });
    })?;
    listen(&doc(), "visibilitychange", |_| ripple_schedule())?;
    ripple_schedule();
    Ok(())
}

fn init_spotlight() -> Result<(), JsValue> {
    for host in elements("[data-home-spot]") {
        let h = host.clone();
        listen(&host, "mousemove", move |e| {
            let Some(m) = e.dyn_ref::<web_sys::MouseEvent>() else {
                return;
            };
            let Ok(nodes) = h.query_selector_all(".ms-spot-card") else {
                return;
            };
            for i in 0..nodes.length() {
                let Some(card) = nodes.get(i).and_then(|n| n.dyn_into::<Element>().ok()) else {
                    continue;
                };
                let r = card.get_bounding_client_rect();
                let sx = m.client_x() as f64 - r.left();
                let sy = m.client_y() as f64 - r.top();
                let _ = card.set_attribute(
                    "style",
                    &format!("--sx:{sx:.1}px;--sy:{sy:.1}px;--sa:1"),
                );
            }
        })?;
        let h = host.clone();
        listen(&host, "mouseleave", move |_| {
            let Ok(nodes) = h.query_selector_all(".ms-spot-card") else {
                return;
            };
            for i in 0..nodes.length() {
                if let Some(card) = nodes.get(i).and_then(|n| n.dyn_into::<Element>().ok()) {
                    let _ = card.set_attribute("style", "--sa:0");
                }
            }
        })?;
    }
    Ok(())
}

fn init_magnetic() -> Result<(), JsValue> {
    for btn in elements("[data-magnetic]") {
        let b = btn.clone();
        listen(&btn, "mousemove", move |e| {
            if reduced_motion() {
                return;
            }
            let Some(m) = e.dyn_ref::<web_sys::MouseEvent>() else {
                return;
            };
            let r = b.get_bounding_client_rect();
            let dx = (m.client_x() as f64 - (r.left() + r.width() * 0.5)).clamp(-36.0, 36.0) * 0.28;
            let dy = (m.client_y() as f64 - (r.top() + r.height() * 0.5)).clamp(-36.0, 36.0) * 0.28;
            let _ = b.set_attribute(
                "style",
                &format!("transform:translate3d({dx:.1}px,{dy:.1}px,0)"),
            );
        })?;
        let b = btn.clone();
        listen(&btn, "mouseleave", move |_| {
            let _ = b.remove_attribute("style");
        })?;
    }
    Ok(())
}

struct ScrambleState {
    label: Element,
    idx: usize,
    tick: usize,
    running: bool,
}

thread_local! {
    static SCRAMBLE: RefCell<Option<ScrambleState>> = const { RefCell::new(None) };
    static SCRAMBLE_FRAME: Closure<dyn FnMut()> = Closure::new(scramble_tick);
}

const SCRAMBLE_PHRASES: [&str; 3] = [
    "RUST AXUM + WEBASSEMBLY",
    "AI AGENT ARCHITECTURE",
    "OBSIDIAN INTERACTIVE LAB",
];
const SCRAMBLE_GLYPHS: &[u8] = b"!<>-_\\/[]{}--=+*^?#0123456789ABCDEF";

fn scramble_tick() {
    let again = SCRAMBLE.with_borrow_mut(|slot| {
        let Some(s) = slot else { return false };
        let phrase = SCRAMBLE_PHRASES[s.idx];
        let total = phrase.len() * 2 + 6;
        let mut out = String::with_capacity(phrase.len());
        for (i, ch) in phrase.chars().enumerate() {
            if ch == ' ' || s.tick >= i * 2 + 3 {
                out.push(ch);
            } else {
                let pick = (js_sys::Math::random() * SCRAMBLE_GLYPHS.len() as f64) as usize;
                out.push(SCRAMBLE_GLYPHS[pick.min(SCRAMBLE_GLYPHS.len() - 1)] as char);
            }
        }
        s.label.set_text_content(Some(&out));
        s.tick += 1;
        if s.tick <= total {
            true
        } else {
            s.label.set_text_content(Some(phrase));
            s.running = false;
            false
        }
    });
    if again {
        SCRAMBLE_FRAME.with(|f| {
            let _ = win().request_animation_frame(f.as_ref().unchecked_ref());
        });
    }
}

fn scramble_start(advance: bool) {
    let kick = SCRAMBLE.with_borrow_mut(|slot| {
        let Some(s) = slot else { return false };
        if advance {
            s.idx = (s.idx + 1) % SCRAMBLE_PHRASES.len();
        }
        if reduced_motion() {
            s.label.set_text_content(Some(SCRAMBLE_PHRASES[s.idx]));
            s.running = false;
            return false;
        }
        s.tick = 0;
        let start = !s.running;
        s.running = true;
        start
    });
    if kick {
        SCRAMBLE_FRAME.with(|f| {
            let _ = win().request_animation_frame(f.as_ref().unchecked_ref());
        });
    }
}

fn init_scramble() -> Result<(), JsValue> {
    let Some(btn) = find("button[data-scramble-eyebrow]") else {
        return Ok(());
    };
    let Ok(Some(label)) = btn.query_selector("span") else {
        return Ok(());
    };
    SCRAMBLE.replace(Some(ScrambleState {
        label,
        idx: 0,
        tick: 0,
        running: false,
    }));
    listen(&btn, "mouseenter", |_| scramble_start(false))?;
    listen(&btn, "click", |_| scramble_start(true))?;
    Ok(())
}

fn init_parallax_poster() -> Result<(), JsValue> {
    for poster in elements("[data-parallax-poster]") {
        let Ok(Some(inner)) = poster.query_selector(".ms-poster-inner") else {
            continue;
        };
        let host = poster.clone();
        let target = inner.clone();
        listen(&poster, "mousemove", move |e| {
            if reduced_motion() {
                return;
            }
            let Some(m) = e.dyn_ref::<web_sys::MouseEvent>() else {
                return;
            };
            let r = host.get_bounding_client_rect();
            let px = ((m.client_x() as f64 - r.left()) / r.width().max(1.0)).clamp(0.0, 1.0);
            let py = ((m.client_y() as f64 - r.top()) / r.height().max(1.0)).clamp(0.0, 1.0);
            let rx = (0.5 - py) * 12.0;
            let ry = (px - 0.5) * 12.0;
            let style = format!(
                "transform:rotateX({rx:.2}deg) rotateY({ry:.2}deg);\
                 --px:{:.1}%;--py:{:.1}%;--pg:1",
                px * 100.0,
                py * 100.0
            );
            let _ = target.set_attribute("style", &style);
        })?;
        let target = inner.clone();
        listen(&poster, "mouseleave", move |_| {
            let _ = target.remove_attribute("style");
        })?;
    }
    Ok(())
}

fn init_reveal() -> Result<(), JsValue> {
    if find("#slides").is_some() {
        return Ok(());
    }
    let targets = elements("[data-reveal]");
    if targets.is_empty() {
        return Ok(());
    }
    let cb = Closure::<dyn FnMut(js_sys::Array, web_sys::IntersectionObserver)>::new(
        |entries: js_sys::Array, observer: web_sys::IntersectionObserver| {
            for entry in entries.iter() {
                let e = entry.unchecked_into::<web_sys::IntersectionObserverEntry>();
                if e.is_intersecting() {
                    let cl = e.target().class_list();
                    let _ = cl.replace("opacity-0", "opacity-100");
                    let _ = cl.replace("translate-y-8", "translate-y-0");
                    observer.unobserve(&e.target());
                }
            }
        },
    );
    let opts = web_sys::IntersectionObserverInit::new();
    opts.set_threshold(&JsValue::from_f64(0.1));
    let observer =
        web_sys::IntersectionObserver::new_with_options(cb.as_ref().unchecked_ref(), &opts)?;
    for el in targets {
        observer.observe(&el);
    }
    cb.forget();
    Ok(())
}

pub fn init() -> Result<(), JsValue> {
    init_home_accent()?;
    init_ripple_bg()?;
    init_scramble()?;
    init_magnetic()?;
    init_spotlight()?;
    init_hero_sculpt()?;
    init_parallax_poster()?;
    init_reveal()?;
    init_cards()?;
    init_compare()?;
    init_ascii()?;
    init_dither()?;
    Ok(())
}
