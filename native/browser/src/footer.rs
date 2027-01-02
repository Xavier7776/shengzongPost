//! Browser-only canvas texture, with the original nearest-neighbor 15×15 UV offsets.
use super::*;
mod gl;
use std::cell::RefCell;
use web_sys::{CanvasRenderingContext2d as Context, HtmlCanvasElement as Canvas};
const N: usize = 15;
const W: f64 = 2299.;
const H: f64 = 600.;
const GREEN: &str = "#059669";
const CYAN: &str = "#0891b2";
const MUTED: &str = "rgba(0,0,0,0.38)";
const DARK: &str = "rgba(0,0,0,0.72)";
type Outcome<T = ()> = Result<T, JsValue>;
fn context(el: &Canvas) -> Outcome<Context> {
    Ok(el
        .get_context("2d")?
        .ok_or("canvas unavailable")?
        .dyn_into()?)
}
fn dark_texture() -> Outcome<Canvas> {
    let src = doc().create_element("canvas")?.dyn_into::<Canvas>()?;
    src.set_width(W as u32);
    src.set_height(H as u32);
    let c = context(&src)?;
    let accent = "#38bdf8";
    c.set_fill_style_str("#06080f");
    c.fill_rect(0., 0., W, H);
    c.set_stroke_style_str("rgba(255,255,255,0.032)");
    for y in (0..600).step_by(40) {
        c.begin_path();
        c.move_to(0., y as f64);
        c.line_to(W, y as f64);
        c.stroke();
    }
    for vx in (0..2300).step_by(120) {
        c.begin_path();
        c.move_to(vx as f64, 0.);
        c.line_to(vx as f64, H);
        c.stroke();
    }
    c.save();
    c.set_global_alpha(0.045);
    c.set_stroke_style_str(accent);
    c.set_line_width(2.);
    for r in [180., 290., 420.] {
        c.begin_path();
        c.arc(W * 0.28, H * 0.52, r, 0., std::f64::consts::TAU)?;
        c.stroke();
    }
    c.restore();
    let x = W * 0.038;
    let text = |s: &str, x: f64, y: f64, col: &str| {
        c.set_fill_style_str(col);
        c.fill_text(s, x, y)
    };
    c.set_font("500 22.8px Inter,sans-serif");
    text("MINDSTACK", x, 74., "rgba(248,250,252,0.48)")?;
    c.set_font("400 25.2px Inter, -apple-system, sans-serif");
    text("Xavier", x, 156., "rgba(248,250,252,0.34)")?;
    c.set_font("800 312px Inter, -apple-system, Arial Black, sans-serif");
    let size = 312. * W * 0.58 / c.measure_text("MindStack")?.width();
    c.set_font(&format!(
        "800 {size}px Inter, -apple-system, Arial Black, sans-serif"
    ));
    let y = 300. + size * 0.22;
    text("Mind", x, y, "#f8fafc")?;
    let mind_w = c.measure_text("Mind")?.width();
    c.save();
    c.set_shadow_color(accent);
    c.set_shadow_blur(32.);
    text("Stack", x + mind_w, y, accent)?;
    c.restore();
    c.set_font("300 33px Inter, -apple-system, sans-serif");
    text(
        "Deep learning · AI Agent · Rust Axum + WebAssembly",
        x,
        y + 54.,
        "rgba(226,232,240,0.48)",
    )?;
    let tx = W * 0.658;
    let width = W * 0.312;
    c.begin_path();
    c.round_rect_with_f64(tx, 58., width, 488., 12.)?;
    c.set_fill_style_str("rgba(15,23,42,0.78)");
    c.fill();
    c.set_stroke_style_str("rgba(255,255,255,0.13)");
    c.set_line_width(1.5);
    c.stroke();
    c.set_fill_style_str("rgba(255,255,255,0.04)");
    c.begin_path();
    c.round_rect_with_f64_sequence(
        tx,
        58.,
        width,
        54.,
        &js_sys::Array::of4(&12.into(), &12.into(), &0.into(), &0.into()),
    )?;
    c.fill();
    c.begin_path();
    c.move_to(tx, 112.);
    c.line_to(tx + width, 112.);
    c.set_stroke_style_str("rgba(255,255,255,0.08)");
    c.stroke();
    for (i, col) in [
        "rgba(255,95,86,0.88)",
        "rgba(255,189,46,0.88)",
        "rgba(39,201,63,0.88)",
    ]
    .iter()
    .enumerate()
    {
        c.begin_path();
        c.arc(
            tx + 24. + i as f64 * 28.,
            85.,
            8.2,
            0.,
            std::f64::consts::TAU,
        )?;
        c.set_fill_style_str(col);
        c.fill();
    }
    c.set_font("400 21.5px 'Courier New',monospace");
    c.set_text_align("center");
    text(
        "mindstack — system telemetry",
        tx + width / 2.,
        93.,
        "rgba(226,232,240,0.45)",
    )?;
    c.set_text_align("left");
    c.set_font("400 23px 'Courier New',monospace");
    let start = tx + 22.;
    let green = "#34d399";
    let cyan = "#38bdf8";
    let muted = "rgba(226,232,240,0.52)";
    let light = "rgba(248,250,252,0.88)";
    let line = |n: f64, pairs: &[(&str, &str)]| -> Outcome {
        let mut left = start;
        for (s, color) in pairs {
            text(s, left, 116. + n * 41., color)?;
            left += c.measure_text(s)?.width();
        }
        Ok(())
    };
    line(1.0, &[("$ ", green), ("mindstack --status", light)])?;
    line(
        2.2,
        &[
            ("[INFO]", cyan),
            (" Stack: ", muted),
            ("Rust Axum · WebAssembly", "#fbbf24"),
        ],
    )?;
    line(
        3.15,
        &[(
            "       PostgreSQL · Maud · Zero JS",
            "rgba(148,163,184,0.45)",
        )],
    )?;
    line(
        4.35,
        &[
            ("[INFO]", cyan),
            (" Engine: ", muted),
            ("Mnemo Agentic RAG · PRAOR", light),
        ],
    )?;
    line(
        5.3,
        &[
            ("[INFO]", cyan),
            (" Modules: ", muted),
            ("Blog · Work · ZhiYu · Gallery", light),
        ],
    )?;
    line(
        6.5,
        &[("  ✓ ", green), ("WebGL2 prism distortion active", muted)],
    )?;
    line(
        7.45,
        &[("  ✓ ", green), ("4K obsidian flagship deployed", muted)],
    )?;
    line(
        8.4,
        &[("  → ", "#a78bfa"), ("continuously evolving...", muted)],
    )?;
    c.set_fill_style_str(accent);
    c.fill_rect(start, 116. + 9.15 * 41., 13., 21.);
    c.begin_path();
    c.arc(x + 8.4, 520.8, 7.2, 0., std::f64::consts::TAU)?;
    c.set_fill_style_str(accent);
    c.fill();
    c.set_font("400 22.8px Inter,sans-serif");
    text(
        "Xavier · Zshengzong",
        x + 26.,
        528.,
        "rgba(226,232,240,0.42)",
    )?;
    Ok(src)
}
fn texture() -> Outcome<Canvas> {
    if doc()
        .document_element()
        .is_some_and(|el| el.has_attribute("data-home") || el.has_attribute("data-obsidian"))
    {
        return dark_texture();
    }
    let src = doc().create_element("canvas")?.dyn_into::<Canvas>()?;
    src.set_width(W as u32);
    src.set_height(H as u32);
    let c = context(&src)?;
    c.set_fill_style_str("#FAFAF8");
    c.fill_rect(0., 0., W, H);
    c.set_stroke_style_str("rgba(0,0,0,0.035)");
    for y in (0..600).step_by(40) {
        c.begin_path();
        c.move_to(0., y as f64);
        c.line_to(W, y as f64);
        c.stroke();
    }
    let x = W * 0.038;
    let text = |s: &str, x: f64, y: f64, col: &str| {
        c.set_fill_style_str(col);
        c.fill_text(s, x, y)
    };
    c.set_font("400 25.2px Inter, -apple-system, sans-serif");
    text("Xavier", x, 156., "rgba(0,0,0,0.25)")?;
    c.set_font("800 312px Inter, -apple-system, Arial Black, sans-serif");
    let size = 312. * W * 0.58 / c.measure_text("MindStack")?.width();
    c.set_font(&format!(
        "800 {size}px Inter, -apple-system, Arial Black, sans-serif"
    ));
    let y = 300. + size * 0.22;
    text("Mind", x, y, "#1a1a1a")?;
    text("Stack", x + c.measure_text("Mind")?.width(), y, "#2563eb")?;
    c.set_font("300 34.8px Inter, -apple-system, sans-serif");
    text(
        "Deep learning · Time series · AI Research",
        x,
        y + 34.8 * 1.55,
        "rgba(0,0,0,0.35)",
    )?;
    let tx = W * 0.658;
    let width = W * 0.335;
    c.begin_path();
    c.round_rect_with_f64(tx, 60., width, 492., 6.)?;
    c.set_fill_style_str("rgba(255,255,255,0.7)");
    c.fill();
    c.set_stroke_style_str("rgba(0,0,0,0.08)");
    c.stroke();
    c.set_fill_style_str("rgba(0,0,0,0.025)");
    c.begin_path();
    c.round_rect_with_f64_sequence(
        tx,
        60.,
        width,
        54.,
        &js_sys::Array::of4(&6.into(), &6.into(), &0.into(), &0.into()),
    )?;
    c.fill();
    c.begin_path();
    c.move_to(tx, 114.);
    c.line_to(tx + width, 114.);
    c.set_stroke_style_str("rgba(0,0,0,0.06)");
    c.stroke();
    for (i, col) in [
        "rgba(255,95,86,0.7)",
        "rgba(255,189,46,0.7)",
        "rgba(39,201,63,0.7)",
    ]
    .iter()
    .enumerate()
    {
        c.begin_path();
        c.arc(
            tx + 22.8 + i as f64 * 27.6,
            87.,
            8.4,
            0.,
            std::f64::consts::TAU,
        )?;
        c.set_fill_style_str(col);
        c.fill();
    }

    c.set_font("400 22.8px 'Courier New',monospace");
    c.set_text_align("center");
    text(
        "mindstack — site status",
        tx + width / 2.,
        96.6,
        "rgba(0,0,0,0.3)",
    )?;
    c.set_text_align("left");
    c.set_font("400 24.6px 'Courier New',monospace");
    let start = tx + 19.2;
    let line = |n: f64, pairs: &[(&str, &str)]| -> Outcome {
        let mut left = start;
        for (s, color) in pairs {
            text(s, left, 114. + n * 24.6 * 1.72, color)?;
            left += c.measure_text(s)?.width();
        }
        Ok(())
    };
    line(1., &[("$ ", GREEN), ("mindstack --status", DARK)])?;
    line(
        2.3,
        &[
            ("[INFO]", CYAN),
            (" Stack: ", MUTED),
            ("Next.js 16 · React 19", "#d97706"),
        ],
    )?;
    line(
        3.3,
        &[("         Tailwind 3 · Neon · Three.js", "rgba(0,0,0,0.2)")],
    )?;
    line(
        4.6,
        &[
            ("[INFO]", CYAN),
            (" Sections: ", MUTED),
            ("Blog · Trending · Projects", DARK),
        ],
    )?;
    line(
        5.6,
        &[
            ("[INFO]", CYAN),
            (" Features: ", MUTED),
            ("Cursor Pets · Avatar Frames", DARK),
        ],
    )?;
    line(
        6.9,
        &[("  ✓ ", GREEN), ("distortion footer deployed", MUTED)],
    )?;
    line(
        7.9,
        &[
            ("  ✓ ", GREEN),
            ("trending cache: stale-while-revalidate", MUTED),
        ],
    )?;
    line(8.9, &[("  → ", "#7c3aed"), ("more coming soon...", MUTED)])?;
    c.set_fill_style_str(GREEN);
    c.fill_rect(start, 114. + 9.9 * 24.6 * 1.72 + 1.968, 13.53, 20.91);
    c.set_font("500 22.8px Inter,sans-serif");
    text("MINDSTACK", x, 72., "rgba(0,0,0,0.45)")?;
    c.begin_path();
    c.arc(x + 8.4, 520.8, 7.2, 0., std::f64::consts::TAU)?;
    c.set_fill_style_str("#2563eb");
    c.fill();
    c.set_font("400 22.8px Inter,sans-serif");
    text("Zshengzong", x + 24., 528., "rgba(0,0,0,0.3)")?;
    Ok(src)
}
struct Field {
    pos: [f64; 2],
    speed: [f64; 2],
    offset: [[f32; 2]; N * N],
}
impl Default for Field {
    fn default() -> Self {
        Self {
            pos: [0.5; 2],
            speed: [0.; 2],
            offset: [[0.; 2]; N * N],
        }
    }
}
impl Field {
    fn step(&mut self) -> bool {
        let mut active = false;
        for (i, d) in self.offset.iter_mut().enumerate() {
            let dist = (self.pos[0] * N as f64 - (i % N) as f64)
                .hypot(self.pos[1] * N as f64 - (i / N) as f64);
            let radius = N as f64 * 0.25;
            let f = if dist < radius {
                (radius / dist).min(10.)
            } else {
                0.
            };
            let prev = *d;
            // The original Float32Array rounds twice per frame.
            for axis in 0..2 {
                let speed = if axis == 0 {
                    self.speed[0]
                } else {
                    -self.speed[1]
                };
                let relaxed = (f64::from(d[axis]) * 0.91) as f32;
                d[axis] = (f64::from(relaxed) + 12. * speed * f) as f32;
                if speed == 0. && d[axis].abs() < 1e-8 {
                    d[axis] = 0.;
                }
                active |= d[axis] != prev[axis];
            }
        }
        active
    }
    fn pulse(&mut self) {
        let denom = (N - 1) as f64;
        for row in 0..N {
            let v = row as f64 / denom;
            let band = (1.0 - ((v - 0.5) / 0.48).powi(2)).max(0.0);
            for col in 0..N {
                let u = col as f64 / denom;
                let i = row * N + col;
                let wave = (u * std::f64::consts::PI).sin()
                    * (0.95 + 0.55 * (u * std::f64::consts::PI * 3.0).cos());
                self.offset[i][0] += (band * wave * 1.15) as f32;
                self.offset[i][1] += (band * (u * std::f64::consts::TAU).sin() * 0.36) as f32;
            }
        }
        self.speed = [0.; 2];
    }
}
struct Surface {
    canvas: Canvas,
    renderer: Option<gl::Renderer>,
    fallback: Option<(Context, Canvas)>,
    field: Field,
}
impl Surface {
    fn draw(&self) -> Outcome {
        let (w, h) = (self.canvas.width(), self.canvas.height());
        if let Some(gl) = &self.renderer {
            gl.draw(&self.field, w as i32, h as i32)?;
        } else if let Some((ctx, src)) = &self.fallback {
            ctx.draw_image_with_html_canvas_element_and_dw_and_dh(src, 0., 0., w as f64, h as f64)?;
        }
        Ok(())
    }
    fn resize(&self) -> Outcome {
        let parent = self
            .canvas
            .parent_element()
            .ok_or("footer")?
            .dyn_into::<web_sys::HtmlElement>()?;
        let (w, h) = (parent.offset_width().max(1), parent.offset_height().max(1));
        let scale = win().device_pixel_ratio().min(2.);
        self.canvas.set_width((w as f64 * scale) as u32);
        self.canvas.set_height((h as f64 * scale) as u32);
        self.canvas
            .style()
            .set_property("width", &format!("{w}px"))?;
        self.canvas
            .style()
            .set_property("height", &format!("{h}px"))?;
        self.draw()
    }
}
thread_local! {
    static WATCH: RefCell<Option<web_sys::IntersectionObserver>>=const{RefCell::new(None)};
    static FOOT: RefCell<Option<Surface>> = const { RefCell::new(None) };
    static BUSY: Cell<bool> = const { Cell::new(false) };
    static PULSED: Cell<bool> = const { Cell::new(false) };
    static FRAME: Closure<dyn FnMut()> = Closure::new(animate);
}
pub(super) fn pulse() {
    if PULSED.get()
        || win()
            .match_media("(prefers-reduced-motion: reduce)")
            .ok()
            .flatten()
            .is_some_and(|m| m.matches())
    {
        return;
    }
    let fired = FOOT.with_borrow_mut(|s| {
        let Some(s) = s else { return false };
        if s.renderer.is_none() {
            return false;
        }
        s.field.pulse();
        true
    });
    if fired {
        PULSED.set(true);
        frame();
    }
}
fn animate() {
    BUSY.set(false);
    let again = FOOT.with_borrow_mut(|s| {
        let Some(s) = s else { return false };
        let active = s.field.step();
        let _ = s.draw();
        active
    });
    if again {
        frame()
    }
}
fn frame() {
    if !BUSY.replace(true) {
        FRAME.with(|f| {
            let _ = win().request_animation_frame(f.as_ref().unchecked_ref());
        })
    }
}
fn setup(canvas: Canvas) -> Outcome {
    let src = texture()?;
    let renderer = gl::Renderer::new(&canvas, &src).ok();
    let fallback = if renderer.is_none() {
        Some((context(&canvas)?, src))
    } else {
        None
    };
    let motion = renderer.is_some();
    let surface = Surface {
        renderer,
        fallback,
        canvas: canvas.clone(),
        field: Field::default(),
    };
    surface.resize()?;
    FOOT.replace(Some(surface));
    if let Some(f) = find("footer") {
        f.class_list().add_1("animate-footer-fade")?;
    }
    listen(&win(), "resize", |_| {
        FOOT.with_borrow(|s| {
            if let Some(s) = s {
                let _ = s.resize();
            }
        })
    })?;
    if !motion
        || win()
            .match_media("(prefers-reduced-motion: reduce)")?
            .is_some_and(|m| m.matches())
    {
        return Ok(());
    }
    let area = canvas.parent_element().ok_or("footer")?;
    listen(&area, "mousemove", |ev| {
        let Some(m) = ev.dyn_ref::<web_sys::MouseEvent>() else {
            return;
        };
        FOOT.with_borrow_mut(|s| {
            if let Some(s) = s {
                let Some(parent) = s.canvas.parent_element() else {
                    return;
                };
                let r = parent.get_bounding_client_rect();
                let pos = [
                    (m.client_x() as f64 - r.left()) / r.width(),
                    1. - (m.client_y() as f64 - r.top()) / r.height(),
                ];
                s.field.speed = [pos[0] - s.field.pos[0], pos[1] - s.field.pos[1]];
                s.field.pos = pos;
            }
        });
        frame()
    })?;
    listen(&area, "mouseleave", |_| {
        FOOT.with_borrow_mut(|s| {
            if let Some(s) = s {
                s.field.speed = [0.; 2]
            }
        });
        frame()
    })?;
    let pcb = Closure::<dyn FnMut(js_sys::Array, web_sys::IntersectionObserver)>::new(
        |entries: js_sys::Array, observer: web_sys::IntersectionObserver| {
            if entries.iter().any(|e| {
                e.unchecked_into::<web_sys::IntersectionObserverEntry>()
                    .is_intersecting()
            }) {
                observer.disconnect();
                pulse();
            }
        },
    );
    let popts = web_sys::IntersectionObserverInit::new();
    popts.set_threshold(&JsValue::from_f64(0.14));
    if let Ok(observer) =
        web_sys::IntersectionObserver::new_with_options(pcb.as_ref().unchecked_ref(), &popts)
    {
        observer.observe(&canvas);
        pcb.forget();
    }
    Ok(())
}
// A new result list may move a previously visible footer below the lazy-load threshold.
pub(super) fn reset_visibility() -> Outcome {
    if let Some(f) = find("footer")
        && !win()
            .match_media("(pointer: coarse)")?
            .is_some_and(|q| q.matches())
        && let Some(sentinel) = find("#footer-sentinel")
    {
        WATCH.with_borrow(|observer| -> Outcome {
            if let Some(observer) = observer {
                f.class_list().remove_1("animate-footer-fade")?;
                f.class_list().add_1("invisible")?;
                observer.disconnect();
                observer.observe(&sentinel);
            }
            Ok(())
        })?;
    }
    Ok(())
}
pub(super) fn init() -> Outcome {
    let Some(canvas) = find("#signature") else {
        return Ok(());
    };
    let canvas = canvas.dyn_into::<Canvas>()?;
    let target = canvas.clone();
    let cb = Closure::<dyn FnMut(js_sys::Array, web_sys::IntersectionObserver)>::new(
        move |entries: js_sys::Array, observer: web_sys::IntersectionObserver| {
            if entries.iter().any(|e| {
                e.unchecked_into::<web_sys::IntersectionObserverEntry>()
                    .is_intersecting()
            }) {
                observer.disconnect();
                if let Some(f) = find("footer") {
                    let _ = f.class_list().remove_1("invisible");
                    let _ = f.class_list().add_1("animate-footer-fade");
                }
                if FOOT.with_borrow(Option::is_none) {
                    let _ = setup(target.clone());
                }
            }
        },
    );
    let opts = web_sys::IntersectionObserverInit::new();
    opts.set_root_margin("200px 0px");
    if let Ok(observer) =
        web_sys::IntersectionObserver::new_with_options(cb.as_ref().unchecked_ref(), &opts)
    {
        observer.observe(&find("#footer-sentinel").unwrap_or_else(|| canvas.clone().into()));
        WATCH.replace(Some(observer));
        cb.forget();
        Ok(())
    } else {
        setup(canvas)
    }
}
#[test]
fn relaxes_after_pointer_leaves() {
    let mut f = Field {
        speed: [0.02, -0.01],
        ..Default::default()
    };
    assert!(f.step());
    let i = 7 * N + 7;
    let prev = f.offset[i];
    assert!(prev[0] > 0. && prev[1] > 0.);
    assert_eq!(f.offset[0], [0.; 2]);
    f.speed = [0.; 2];
    f.step();
    assert_eq!(f.offset[i][0], (f64::from(prev[0]) * 0.91) as f32);
    for _ in 0..230 {
        f.step();
    }
    assert!(!f.step());
}
