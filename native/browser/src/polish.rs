//! Interactive polish & visual effects: 3D glare cards, split compare blocks,
//! secondary action sparks, form error shake, blur swaps, ASCII banner, and Bayer dither.
use super::*;
use std::{cell::RefCell, f64::consts::TAU};
use web_sys::{
    CanvasRenderingContext2d as Ctx, HtmlCanvasElement as Canvas, HtmlImageElement,
    WebGl2RenderingContext as Gl, WebGlProgram, WebGlUniformLocation,
};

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
            EARTH.with_borrow_mut(|slot| {
                if let Some(e) = slot {
                    e.accent = earth_accent_rgb(&key);
                    earth_draw(e);
                }
            });
        })?;
    }
    Ok(())
}

const EARTH_VS: &str = r#"#version 300 es
layout(location=0) in vec2 pos;
void main(){ gl_Position=vec4(pos,0.0,1.0); }"#;

const EARTH_FS: &str = r#"#version 300 es
precision highp float;
uniform vec2 uRes;
uniform float uTime;
uniform vec2 uRot;
uniform vec3 uAccent;
uniform float uTexMix;
uniform sampler2D uNight;
uniform sampler2D uDay;
uniform sampler2D uBump;
uniform sampler2D uWater;
uniform sampler2D uClouds;
out vec4 fragColor;
const float PI = 3.14159265;
const float TAU = 6.28318530;
float hash21(vec2 p){
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}
float starLayer(vec2 uv, float scale){
    vec2 g = uv * scale;
    vec2 id = floor(g);
    vec2 f = fract(g) - 0.5;
    float n = hash21(id);
    if (n < 0.955) return 0.0;
    vec2 off = (vec2(hash21(id + 3.1), hash21(id + 7.4)) - 0.5) * 0.7;
    float d = length(f - off);
    return smoothstep(0.065, 0.0, d) * (0.35 + 0.65 * n);
}
mat2 rot2(float a){ float c = cos(a), s = sin(a); return mat2(c, -s, s, c); }
void main(){
    float aspect = uRes.x / max(1.0, uRes.y);
    float portrait = 1.0 - smoothstep(0.85, 1.25, aspect);
    vec2 p = (gl_FragCoord.xy - 0.5 * uRes) / uRes.y;
    vec3 ro = vec3(0.0, 0.0, 3.05);
    vec3 rd = normalize(vec3(p, -1.75));
    vec3 center = mix(vec3(0.54, -0.02, -0.15), vec3(0.08, -0.32, -0.15), portrait);
    float R = mix(0.86, 0.72, portrait);
    vec3 oc = ro - center;
    float b = dot(oc, rd);
    float c = dot(oc, oc) - R * R;
    float h = b * b - c;
    vec3 spaceCol = vec3(0.010, 0.014, 0.024);
    float st = starLayer(p, 48.0) + 0.6 * starLayer(p + 1.37, 96.0);
    spaceCol += vec3(0.88, 0.92, 1.0) * st * 0.9;
    float closest = sqrt(max(0.0, dot(oc, oc) - b * b));
    vec3 atmoSky = mix(vec3(0.28, 0.62, 1.0), uAccent, 0.14);
    float outerHalo = exp(-max(0.0, closest - R) * 18.0);
    float wideHalo = exp(-max(0.0, closest - R) * 6.5);
    vec3 L = normalize(vec3(0.72, 0.34, 0.60));
    if (h < 0.0) {
        vec3 rimDir = normalize(ro + rd * (-b) - center);
        float sunSide = smoothstep(-0.35, 0.55, dot(rimDir, L));
        vec3 glow = atmoSky * (outerHalo * 0.62 + wideHalo * 0.16) * (0.28 + 0.85 * sunSide);
        fragColor = vec4(spaceCol + glow, 1.0);
        return;
    }
    vec3 hp = ro + rd * (-b - sqrt(h));
    vec3 N = normalize(hp - center);
    float ay = 0.41 + uRot.y;
    float ax = uRot.x + uTime * 0.024;
    vec3 sn = N;
    sn.yz = rot2(ay) * sn.yz;
    sn.xz = rot2(ax) * sn.xz;
    float lon = atan(sn.x, sn.z);
    float lat = asin(clamp(sn.y, -1.0, 1.0));
    vec2 uv = vec2(lon / TAU + 0.5, clamp(0.5 - lat / PI, 0.0, 1.0));
    vec3 dayTex = texture(uDay, uv).rgb;
    vec3 nightTex = texture(uNight, uv).rgb;
    float water = texture(uWater, uv).r;
    vec2 cuv = vec2(uv.x + uTime * 0.0022, uv.y);
    float cloud = texture(uClouds, cuv).a;
    float eps = 1.0 / 2048.0;
    float hL = texture(uBump, uv - vec2(eps, 0.0)).r;
    float hR = texture(uBump, uv + vec2(eps, 0.0)).r;
    float hD = texture(uBump, vec2(uv.x, clamp(uv.y + eps, 0.0, 1.0))).r;
    float hU = texture(uBump, vec2(uv.x, clamp(uv.y - eps, 0.0, 1.0))).r;
    vec3 tLocal = normalize(vec3(cos(lon), 0.0, -sin(lon)));
    vec3 bLocal = normalize(vec3(-sin(lat) * sin(lon), cos(lat), -sin(lat) * cos(lon)));
    vec3 tw = tLocal;
    tw.xz = rot2(-ax) * tw.xz;
    tw.yz = rot2(-ay) * tw.yz;
    vec3 bw = bLocal;
    bw.xz = rot2(-ax) * bw.xz;
    bw.yz = rot2(-ay) * bw.yz;
    float relief = (1.0 - water) * 3.8 * uTexMix;
    vec3 Np = normalize(N + (tw * (hL - hR) + bw * (hD - hU)) * relief);
    float sU = dot(L, tw) * 0.008;
    float sV = -dot(L, bw) * 0.008;
    float cloudShadow = texture(uClouds, vec2(cuv.x + sU, clamp(cuv.y + sV, 0.0, 1.0))).a;
    float ndotl = dot(N, L);
    float ndotlBump = dot(Np, L);
    float dayMask = smoothstep(-0.14, 0.22, ndotl);
    float nightMask = smoothstep(0.14, -0.22, ndotl);
    float twilight = exp(-pow((ndotl + 0.01) * 9.0, 2.0));
    vec3 H = normalize(L - rd);
    float spec = pow(max(dot(N, H), 0.0), 42.0) * water * max(ndotl, 0.0) * (1.0 - cloud * 0.8) * 0.58 * uTexMix;
    vec3 fallbackDay = vec3(0.03, 0.14, 0.28);
    vec3 albedo = mix(fallbackDay, dayTex, uTexMix);
    albedo = mix(albedo, pow(max(albedo, vec3(0.0)), vec3(0.95)) * 1.12, 0.55 * uTexMix);
    float shade = 0.06 + 1.18 * max(ndotlBump, 0.0);
    vec3 dayCol = albedo * shade * (1.0 - cloudShadow * 0.34 * uTexMix) + vec3(0.86, 0.94, 1.0) * spec;
    vec3 cloudCol = vec3(0.94, 0.96, 1.0) * (0.14 + 1.08 * max(ndotl, 0.0));
    dayCol = mix(dayCol, cloudCol, cloud * 0.72 * uTexMix);
    vec3 nightBase = albedo * 0.045 + vec3(0.008, 0.014, 0.028);
    vec3 cityLights = pow(nightTex, vec3(0.88)) * vec3(2.8, 1.95, 1.05) * (1.0 - cloud * 0.42) * uTexMix;
    vec3 nightCol = nightBase + cityLights * (0.95 * nightMask);
    nightCol = mix(nightCol, vec3(0.018, 0.024, 0.038), cloud * 0.18 * uTexMix * nightMask);
    vec3 col = mix(nightCol, dayCol, dayMask);
    col += vec3(0.95, 0.44, 0.16) * twilight * 0.24 * (1.0 - water * 0.25);
    float ndotv = max(dot(N, -rd), 0.0);
    float fresnel = pow(1.0 - ndotv, 4.4);
    float scatter = pow(1.0 - ndotv, 1.8) * 0.11;
    col += atmoSky * (fresnel * (0.95 + 0.65 * max(ndotl, 0.0)) + scatter * max(ndotl, 0.05));
    col = pow(max(col / (col + vec3(0.96)), vec3(0.0)), vec3(0.94));
    fragColor = vec4(col, 1.0);
}"#;

struct EarthPin {
    el: Element,
    x: f64,
    y: f64,
    z: f64,
}

fn earth_accent_rgb(key: &str) -> [f32; 3] {
    match key {
        "titanium" => [0.89, 0.91, 0.94],
        "crimson" => [1.0, 0.30, 0.18],
        "gold" => [0.83, 0.69, 0.42],
        _ => [0.22, 0.74, 0.97],
    }
}

fn earth_smoothstep(e0: f64, e1: f64, v: f64) -> f64 {
    let t = ((v - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn earth_region_target(key: &str) -> Option<(f64, f64)> {
    match key {
        "east-asia" => Some((1.88, 0.06)),
        "europe" => Some((0.17, 0.25)),
        "americas" => Some((-1.71, 0.18)),
        _ => None,
    }
}

struct EarthState {
    hero: Element,
    canvas: Canvas,
    gl: Gl,
    u_res: WebGlUniformLocation,
    u_time: WebGlUniformLocation,
    u_rot: WebGlUniformLocation,
    u_accent: WebGlUniformLocation,
    u_tex_mix: WebGlUniformLocation,
    pins: Vec<EarthPin>,
    accent: [f32; 3],
    tex_mix: f32,
    smooth_mix: f32,
    rot_x: f64,
    rot_y: f64,
    target_rot: Option<(f64, f64)>,
    drag_vel: f64,
    tilt_x: f64,
    tilt_y: f64,
    cur_tilt_x: f64,
    cur_tilt_y: f64,
    dragging: bool,
    last_x: f64,
    last_y: f64,
    loaded_core: u8,
    visible: bool,
    busy: bool,
    last_ms: f64,
    time_s: f64,
}

thread_local! {
    static EARTH: RefCell<Option<EarthState>> = const { RefCell::new(None) };
    static EARTH_FRAME: Closure<dyn FnMut()> = Closure::new(earth_tick);
}

fn earth_compile(gl: &Gl, kind: u32, src: &str) -> Result<web_sys::WebGlShader, JsValue> {
    let s = gl.create_shader(kind).ok_or("shader")?;
    gl.shader_source(&s, src);
    gl.compile_shader(&s);
    if gl.get_shader_parameter(&s, Gl::COMPILE_STATUS).as_bool() != Some(true) {
        return Err(gl.get_shader_info_log(&s).unwrap_or_default().into());
    }
    Ok(s)
}

fn earth_draw(e: &EarthState) {
    let w = e.hero.client_width().max(1) as f64;
    let h = e.hero.client_height().max(1) as f64;
    let dpr = win().device_pixel_ratio().clamp(1.0, 1.75);
    let pw = (w * dpr).round() as u32;
    let ph = (h * dpr).round() as u32;
    if e.canvas.width() != pw || e.canvas.height() != ph {
        e.canvas.set_width(pw);
        e.canvas.set_height(ph);
    }
    let rx = e.rot_x + e.cur_tilt_x;
    let ry = e.rot_y + e.cur_tilt_y;
    let gl = &e.gl;
    gl.viewport(0, 0, pw as i32, ph as i32);
    gl.uniform2f(Some(&e.u_res), pw as f32, ph as f32);
    gl.uniform1f(Some(&e.u_time), e.time_s as f32);
    gl.uniform2f(Some(&e.u_rot), rx as f32, ry as f32);
    gl.uniform3f(Some(&e.u_accent), e.accent[0], e.accent[1], e.accent[2]);
    gl.uniform1f(Some(&e.u_tex_mix), e.smooth_mix);
    gl.draw_arrays(Gl::TRIANGLES, 0, 6);

    let aspect = w / h.max(1.0);
    let portrait = 1.0 - earth_smoothstep(0.85, 1.25, aspect);
    let cx = 0.54 + (0.08 - 0.54) * portrait;
    let cy = -0.02 + (-0.32 - (-0.02)) * portrait;
    let cz = -0.15;
    let radius = 0.86 + (0.72 - 0.86) * portrait;
    let (sax, cax) = (-(rx + e.time_s * 0.024)).sin_cos();
    let (say, cay) = (-(0.41 + ry)).sin_cos();
    for pin in &e.pins {
        let x1 = cax * pin.x + sax * pin.z;
        let z1 = -sax * pin.x + cax * pin.z;
        let y2 = cay * pin.y + say * z1;
        let z2 = -say * pin.y + cay * z1;
        let wx = cx + x1 * radius;
        let wy = cy + y2 * radius;
        let wz = cz + z2 * radius;
        let rz = wz - 3.05;
        let dist = (wx * wx + wy * wy + rz * rz).sqrt().max(1e-4);
        let ndotv = (x1 * (-wx) + y2 * (-wy) + z2 * (-rz)) / dist;
        let inv_z = 1.75 / (-rz).max(0.25);
        let sx = w * 0.5 + wx * inv_z * h;
        let sy = h * 0.5 - wy * inv_z * h;
        let mut op = earth_smoothstep(0.24, 0.50, ndotv);
        if w >= 900.0 {
            op *= earth_smoothstep(w * 0.34, w * 0.47, sx);
        }
        let style = format!("transform:translate3d({sx:.1}px,{sy:.1}px,0);opacity:{op:.3}");
        let _ = pin.el.set_attribute("style", &style);
    }
}

fn earth_schedule() {
    EARTH.with_borrow_mut(|slot| {
        if let Some(e) = slot {
            if !e.visible || e.busy || doc().hidden() {
                return;
            }
            e.busy = true;
            EARTH_FRAME.with(|f| {
                let _ = win().request_animation_frame(f.as_ref().unchecked_ref());
            });
        }
    });
}

fn earth_tick() {
    let again = EARTH.with_borrow_mut(|slot| {
        let Some(e) = slot else { return false };
        e.busy = false;
        if !e.visible || doc().hidden() {
            return false;
        }
        let now = win().performance().map_or(0.0, |p| p.now());
        if !reduced_motion() {
            if e.last_ms > 0.0 {
                e.time_s += ((now - e.last_ms) / 1000.0).min(0.05);
            }
            if let Some((tx, ty)) = e.target_rot {
                e.rot_x += (tx - e.rot_x) * 0.09;
                e.rot_y += (ty - e.rot_y) * 0.09;
                if (tx - e.rot_x).abs() < 0.002 && (ty - e.rot_y).abs() < 0.002 {
                    e.rot_x = tx;
                    e.rot_y = ty;
                    e.target_rot = None;
                }
            } else if !e.dragging {
                e.rot_x += e.drag_vel;
                e.drag_vel *= 0.94;
            }
            e.cur_tilt_x += (e.tilt_x - e.cur_tilt_x) * 0.08;
            e.cur_tilt_y += (e.tilt_y - e.cur_tilt_y) * 0.08;
            e.smooth_mix += (e.tex_mix - e.smooth_mix) * 0.1;
            earth_draw(e);
        }
        e.last_ms = now;
        !reduced_motion()
    });
    if again {
        earth_schedule();
    }
}

fn earth_load_tex(
    gl: &Gl,
    prog: &WebGlProgram,
    unit: u32,
    name: &str,
    url: &str,
    is_core: bool,
) -> Result<(), JsValue> {
    let tex = gl.create_texture().ok_or("texture")?;
    gl.active_texture(Gl::TEXTURE0 + unit);
    gl.bind_texture(Gl::TEXTURE_2D, Some(&tex));
    gl.uniform1i(gl.get_uniform_location(prog, name).as_ref(), unit as i32);
    let px = [0u8, 0u8, 0u8, 255u8];
    let _ = gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
        Gl::TEXTURE_2D,
        0,
        Gl::RGBA as i32,
        1,
        1,
        0,
        Gl::RGBA,
        Gl::UNSIGNED_BYTE,
        Some(&px),
    );
    for (p, v) in [
        (Gl::TEXTURE_WRAP_S, Gl::REPEAT),
        (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
        (Gl::TEXTURE_MIN_FILTER, Gl::LINEAR),
        (Gl::TEXTURE_MAG_FILTER, Gl::LINEAR),
    ] {
        gl.tex_parameteri(Gl::TEXTURE_2D, p, v as i32);
    }
    let img = HtmlImageElement::new()?;
    img.set_cross_origin(Some("anonymous"));
    let gl_c = gl.clone();
    let tex_c = tex.clone();
    let img_c = img.clone();
    listen(&img, "load", move |_| {
        gl_c.active_texture(Gl::TEXTURE0 + unit);
        gl_c.bind_texture(Gl::TEXTURE_2D, Some(&tex_c));
        let _ = gl_c.tex_image_2d_with_u32_and_u32_and_html_image_element(
            Gl::TEXTURE_2D,
            0,
            Gl::RGBA as i32,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            &img_c,
        );
        EARTH.with_borrow_mut(|slot| {
            if let Some(e) = slot {
                if is_core {
                    e.loaded_core = e.loaded_core.saturating_add(1);
                    if e.loaded_core >= 3 {
                        e.tex_mix = 1.0;
                    }
                }
                earth_draw(e);
            }
        });
    })?;
    img.set_src(url);
    Ok(())
}

fn init_hero_earth() -> Result<(), JsValue> {
    let (Some(hero), Some(el)) = (find(".ms-hero"), find("canvas[data-hero-earth]")) else {
        return Ok(());
    };
    let Ok(canvas) = el.dyn_into::<Canvas>() else {
        return Ok(());
    };
    let opts = js_sys::Object::new();
    js_sys::Reflect::set(&opts, &"alpha".into(), &JsValue::FALSE)?;
    js_sys::Reflect::set(&opts, &"antialias".into(), &JsValue::TRUE)?;
    js_sys::Reflect::set(&opts, &"powerPreference".into(), &"high-performance".into())?;
    let Ok(Some(ctx)) = canvas.get_context_with_context_options("webgl2", &opts) else {
        return Ok(());
    };
    let Ok(gl) = ctx.dyn_into::<Gl>() else {
        return Ok(());
    };
    let (Ok(vs), Ok(fs)) = (
        earth_compile(&gl, Gl::VERTEX_SHADER, EARTH_VS),
        earth_compile(&gl, Gl::FRAGMENT_SHADER, EARTH_FS),
    ) else {
        return Ok(());
    };
    let Some(prog) = gl.create_program() else {
        return Ok(());
    };
    gl.attach_shader(&prog, &vs);
    gl.attach_shader(&prog, &fs);
    gl.link_program(&prog);
    gl.delete_shader(Some(&vs));
    gl.delete_shader(Some(&fs));
    if gl.get_program_parameter(&prog, Gl::LINK_STATUS).as_bool() != Some(true) {
        return Ok(());
    }
    gl.use_program(Some(&prog));
    let verts: [f32; 12] = [-1., -1., 1., -1., -1., 1., -1., 1., 1., -1., 1., 1.];
    let quad_buf = gl.create_buffer().ok_or("buffer")?;
    gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&quad_buf));
    let data = js_sys::Float32Array::from(&verts[..]);
    gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &data, Gl::STATIC_DRAW);
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_with_i32(0, 2, Gl::FLOAT, false, 0, 0);

    let (Some(u_res), Some(u_time), Some(u_rot), Some(u_accent), Some(u_tex_mix)) = (
        gl.get_uniform_location(&prog, "uRes"),
        gl.get_uniform_location(&prog, "uTime"),
        gl.get_uniform_location(&prog, "uRot"),
        gl.get_uniform_location(&prog, "uAccent"),
        gl.get_uniform_location(&prog, "uTexMix"),
    ) else {
        return Ok(());
    };
    let pins = elements("[data-earth-pins] [data-pin]")
        .into_iter()
        .filter_map(|pin_el| {
            let la = pin_el.get_attribute("data-lat")?.parse::<f64>().ok()?;
            let lo = pin_el.get_attribute("data-lon")?.parse::<f64>().ok()?;
            let la = la.to_radians();
            let lo = lo.to_radians();
            Some(EarthPin {
                el: pin_el,
                x: la.cos() * lo.sin(),
                y: la.sin(),
                z: la.cos() * lo.cos(),
            })
        })
        .collect::<Vec<_>>();
    let key = doc()
        .document_element()
        .and_then(|r| r.get_attribute("data-home-accent"))
        .unwrap_or_default();
    let _ = canvas.class_list().add_1("is-live");
    let _ = hero.class_list().add_1("is-earth-live");
    let state = EarthState {
        hero: hero.clone(),
        canvas,
        gl: gl.clone(),
        u_res,
        u_time,
        u_rot,
        u_accent,
        u_tex_mix,
        pins,
        accent: earth_accent_rgb(&key),
        tex_mix: 0.0,
        smooth_mix: 0.0,
        rot_x: 1.88,
        rot_y: 0.06,
        target_rot: None,
        drag_vel: 0.0,
        tilt_x: 0.0,
        tilt_y: 0.0,
        cur_tilt_x: 0.0,
        cur_tilt_y: 0.0,
        dragging: false,
        last_x: 0.0,
        last_y: 0.0,
        loaded_core: 0,
        visible: true,
        busy: false,
        last_ms: 0.0,
        time_s: 0.0,
    };
    earth_draw(&state);
    EARTH.replace(Some(state));

    let night = "https://cdn.jsdelivr.net/npm/three-globe/example/img/earth-night.jpg";
    let day = "https://cdn.jsdelivr.net/gh/turban/webgl-earth@master/images/2_no_clouds_4k.jpg";
    let bump = "https://cdn.jsdelivr.net/gh/turban/webgl-earth@master/images/elev_bump_4k.jpg";
    let water = "https://cdn.jsdelivr.net/npm/three-globe/example/img/earth-water.png";
    let clouds = "https://cdn.jsdelivr.net/gh/mrdoob/three.js@dev/examples/textures/planets/earth_clouds_1024.png";
    let _ = earth_load_tex(&gl, &prog, 0, "uNight", night, true);
    let _ = earth_load_tex(&gl, &prog, 1, "uDay", day, true);
    let _ = earth_load_tex(&gl, &prog, 2, "uBump", bump, true);
    let _ = earth_load_tex(&gl, &prog, 3, "uWater", water, false);
    let _ = earth_load_tex(&gl, &prog, 4, "uClouds", clouds, false);

    for btn in elements("button[data-earth-region]") {
        let b = btn.clone();
        listen(&btn, "click", move |_| {
            let key = b.get_attribute("data-earth-region").unwrap_or_default();
            let Some((tx, ty)) = earth_region_target(&key) else {
                return;
            };
            for item in elements("button[data-earth-region]") {
                let on = item.get_attribute("data-earth-region").as_deref() == Some(&key);
                let _ = item.set_attribute("aria-pressed", if on { "true" } else { "false" });
            }
            EARTH.with_borrow_mut(|slot| {
                if let Some(st) = slot {
                    let tau = std::f64::consts::TAU;
                    let pi = std::f64::consts::PI;
                    let desired = tx - st.time_s * 0.024;
                    let mut diff = (desired - st.rot_x + pi) % tau - pi;
                    if diff < -pi {
                        diff += tau;
                    }
                    st.drag_vel = 0.0;
                    if reduced_motion() {
                        st.rot_x += diff;
                        st.rot_y = ty;
                        st.target_rot = None;
                        earth_draw(st);
                    } else {
                        st.target_rot = Some((st.rot_x + diff, ty));
                    }
                }
            });
            earth_schedule();
        })?;
    }

    let area = hero.clone();
    listen(&hero, "pointerdown", move |e| {
        if let Some(t) = target(&e)
            && t.closest("a,button").ok().flatten().is_some()
        {
            return;
        }
        if let Some(p) = e.dyn_ref::<web_sys::PointerEvent>() {
            let x = p.client_x() as f64;
            let y = p.client_y() as f64;
            EARTH.with_borrow_mut(|slot| {
                if let Some(st) = slot {
                    st.dragging = true;
                    st.last_x = x;
                    st.last_y = y;
                    st.drag_vel = 0.0;
                    st.target_rot = None;
                }
            });
            let _ = area.class_list().add_1("is-earth-dragging");
        }
    })?;
    let area = hero.clone();
    listen(&doc(), "pointermove", move |e| {
        let Some(p) = e.dyn_ref::<web_sys::PointerEvent>() else {
            return;
        };
        let cx = p.client_x() as f64;
        let cy = p.client_y() as f64;
        let r = area.get_bounding_client_rect();
        EARTH.with_borrow_mut(|slot| {
            if let Some(st) = slot {
                if r.height() > 0.0 && cy >= r.top() && cy <= r.bottom() {
                    st.tilt_x = ((cx - r.left()) / r.width().max(1.0) - 0.5) * 0.08;
                    st.tilt_y = ((cy - r.top()) / r.height().max(1.0) - 0.5) * 0.05;
                }
                if !st.dragging {
                    return;
                }
                let dx = cx - st.last_x;
                let dy = cy - st.last_y;
                st.last_x = cx;
                st.last_y = cy;
                st.drag_vel = -dx * 0.0042;
                st.rot_x += st.drag_vel;
                st.rot_y = (st.rot_y + dy * 0.0024).clamp(-0.48, 0.55);
                if reduced_motion() {
                    earth_draw(st);
                }
            }
        });
    })?;
    let area = hero.clone();
    listen(&doc(), "pointerup", move |_| {
        EARTH.with_borrow_mut(|slot| {
            if let Some(st) = slot {
                st.dragging = false;
            }
        });
        let _ = area.class_list().remove_1("is-earth-dragging");
    })?;
    listen(&hero, "pointerleave", |_| {
        EARTH.with_borrow_mut(|slot| {
            if let Some(st) = slot {
                st.tilt_x = 0.0;
                st.tilt_y = 0.0;
            }
        });
    })?;
    let obs_cb = Closure::<dyn FnMut(js_sys::Array)>::new(|entries: js_sys::Array| {
        if let Ok(entry) = entries
            .get(0)
            .dyn_into::<web_sys::IntersectionObserverEntry>()
        {
            let show = entry.is_intersecting();
            EARTH.with_borrow_mut(|slot| {
                if let Some(st) = slot {
                    st.visible = show;
                    st.last_ms = 0.0;
                }
            });
            if show {
                earth_schedule();
            }
        }
    });
    let observer = web_sys::IntersectionObserver::new(obs_cb.as_ref().unchecked_ref())?;
    observer.observe(&hero);
    obs_cb.forget();
    listen(&win(), "resize", |_| {
        EARTH.with_borrow(|slot| {
            if let Some(st) = slot {
                earth_draw(st);
            }
        });
    })?;
    listen(&doc(), "visibilitychange", |_| earth_schedule())?;
    earth_schedule();
    Ok(())
}

fn init_hero_parallax() -> Result<(), JsValue> {
    let (Some(hero), Some(media)) = (find(".ms-hero"), find("[data-hero-media]")) else {
        return Ok(());
    };
    let area = hero.clone();
    let target = media.clone();
    listen(&hero, "mousemove", move |e| {
        if reduced_motion() {
            return;
        }
        let Some(m) = e.dyn_ref::<web_sys::MouseEvent>() else {
            return;
        };
        let r = area.get_bounding_client_rect();
        let px = ((m.client_x() as f64 - r.left()) / r.width().max(1.0) - 0.5).clamp(-0.5, 0.5);
        let py = ((m.client_y() as f64 - r.top()) / r.height().max(1.0) - 0.5).clamp(-0.5, 0.5);
        let tx = -px * 26.0;
        let ty = -py * 18.0;
        let _ = target.set_attribute(
            "style",
            &format!("transform:translate3d({tx:.1}px,{ty:.1}px,0) scale(1.06)"),
        );
    })?;
    let target = media.clone();
    listen(&hero, "mouseleave", move |_| {
        let _ = target.set_attribute("style", "transform:translate3d(0,0,0) scale(1.06)");
    })?;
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
                let _ =
                    card.set_attribute("style", &format!("--sx:{sx:.1}px;--sy:{sy:.1}px;--sa:1"));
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
    "DEEP LEARNING · AI AGENT · RUST AXUM",
    "MNEMO AGENTIC RAG · PRAOR ENGINE",
    "NATIVE WEBASSEMBLY · ZERO JS FRAMEWORK",
];
const SCRAMBLE_GLYPHS: &[u8] = b"!<>-_\\/[]{}--=+*^?#0123456789ABCDEF";

fn scramble_tick() {
    let again = SCRAMBLE.with_borrow_mut(|slot| {
        let Some(s) = slot else { return false };
        let phrase = SCRAMBLE_PHRASES[s.idx];
        let total = phrase.len() * 2 + 6;
        let mut out = String::with_capacity(phrase.len());
        for (i, ch) in phrase.chars().enumerate() {
            if ch == ' ' || ch == '·' || s.tick >= i * 2 + 3 {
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
    init_hero_earth()?;
    init_hero_parallax()?;
    init_scramble()?;
    init_magnetic()?;
    init_spotlight()?;
    init_parallax_poster()?;
    init_reveal()?;
    init_cards()?;
    init_compare()?;
    init_ascii()?;
    init_dither()?;
    Ok(())
}
