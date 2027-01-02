mod layout;
use super::learn::{data, f, list};
use super::*;
use maud::html;
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
};
type Point = (f64, f64);
#[derive(Default)]
struct Graph {
    nodes: Vec<Value>,
    edges: Vec<Value>,
    focus: String,
    near: bool,
    pan: Point,
    scale: f64,
    offset: HashMap<String, Point>,
    drag: Option<(String, Point, Point)>,
    moved: bool,
    anchor: String,
    map: layout::Layout,
    followers: Vec<layout::Follower>,
    node_els: Vec<Element>,
    path_els: Vec<Element>,
    node_index: HashMap<String, usize>,
    adj: HashMap<String, Vec<usize>>,
    fit: f64,
    delta: Point,
    frame: bool,
    last: f64,
    pointer: i32,
    instant: bool,
}
thread_local! {
    static MAP: RefCell<Graph> = RefCell::new(Graph::default());
    static RESIZE_TIMER: Cell<Option<i32>> = const { Cell::new(None) };
    static GRAPH_FRAME: Closure<dyn FnMut(f64)> = Closure::new(graph_tick);
    static RESIZE_CB: Closure<dyn FnMut()> = Closure::new(|| {
        RESIZE_TIMER.set(None);
        let _ = draw(true);
    });
}
fn graph_tick(now: f64) {
    let again = MAP.with_borrow_mut(|g| {
        g.frame = false;
        let dt = if g.last == 0. { 16. } else { now - g.last };
        g.last = now;
        let mut active = false;
        let mut dirty = Vec::with_capacity(g.followers.len() + 1);
        if let Some((key, _, _)) = &g.drag
            && !key.is_empty()
        {
            dirty.push(key.clone());
        }
        for n in &mut g.followers {
            if n.step(g.delta, dt, g.instant, &mut g.offset) {
                active = true;
            }
            dirty.push(n.key().to_owned());
        }
        render_dirty(g, &dirty);
        show("[data-map=reset]", !g.offset.is_empty());
        active
    });
    if again {
        animate()
    }
}
fn connected(g: &Graph, id: &str) -> bool {
    g.edges
        .iter()
        .any(|e| e["a"] == g.focus && e["b"] == id || e["b"] == g.focus && e["a"] == id)
}
fn render_detail(g: &Graph) -> Outcome<()> {
    let Some(current) = g.nodes.iter().find(|n| n["id"] == g.focus) else {
        return Ok(());
    };
    el("#graph-detail")?.set_inner_html(
        &html! {
            small{(f(current,"folder"))}
            h2{(f(current,"title"))}
            a.primary href=(format!("/notes?id={}", g.focus)){"打开笔记 ↗"}
            h3{"双向关联"}
            @for n in &g.nodes {
                @if connected(g, f(n, "id")) {
                    div.study-row{
                        button data-map="select" data-node=(f(n,"id")){(f(n,"title"))}
                        button data-map="unlink" data-node=(f(n,"id")) title="取消关联"{"×"}
                    }
                }
            }
            select id="graph-other" aria-label="添加关联"{
                option value=""{"选择笔记"}
                @for n in &g.nodes {
                    @if n["id"] != g.focus && !connected(g, f(n, "id")) {
                        option value=(f(n,"id")){(f(n,"title"))}
                    }
                }
            }
            button.primary data-map="link"{"添加关联"}
        }
        .into_string(),
    );
    Ok(())
}
fn highlight_in_place(g: &Graph) {
    for (i, (key, _, _)) in g.map.nodes.iter().enumerate() {
        if let Some(btn) = g.node_els.get(i) {
            set(btn, "aria-pressed", g.focus == *key);
            set(btn, "data-near", connected(g, key));
        }
    }
    for (i, (a, b, strong)) in g.map.links.iter().enumerate() {
        if let Some(path) = g.path_els.get(i) {
            let stroke = if !*strong {
                "#aab8b0"
            } else if a == &g.focus || b == &g.focus {
                "#1956ed"
            } else {
                "#778c81"
            };
            set(path, "stroke", stroke);
        }
    }
}
fn position_node(el: &Element, x: f64, y: f64) {
    set(
        el,
        "style",
        format!("transform:translate3d({x:.1}px,{y:.1}px,0)"),
    );
}
fn update_edge(path: &Element, g: &Graph, a: &str, b: &str, strong: bool) {
    let (x, y) = g.map.shifted(a, &g.offset);
    let (u, v) = g.map.shifted(b, &g.offset);
    let d = if strong {
        format!(
            "M{x:.1} {y:.1} Q{:.1} {:.1} {u:.1} {v:.1}",
            (x + u) / 2.,
            (y + v) / 2. - 58.
        )
    } else {
        format!("M{x:.1} {y:.1} L{u:.1} {v:.1}")
    };
    set(path, "d", d);
}
fn cache_dom(g: &mut Graph, world: &Element) {
    g.node_els.clear();
    g.path_els.clear();
    g.node_index.clear();
    g.adj.clear();
    let buttons = world.get_elements_by_tag_name("button");
    for (i, (k, _, _)) in g.map.nodes.iter().enumerate() {
        if let Some(btn) = buttons.item(i as u32) {
            g.node_index.insert(k.clone(), g.node_els.len());
            g.node_els.push(btn);
        }
    }
    if let Some(svg) = world.first_element_child() {
        let arcs = svg.children();
        for (i, (a, b, _)) in g.map.links.iter().enumerate() {
            if let Some(path) = arcs.item(i as u32) {
                g.adj.entry(a.clone()).or_default().push(i);
                g.adj.entry(b.clone()).or_default().push(i);
                g.path_els.push(path);
            }
        }
    }
}
fn draw(fit: bool) -> Outcome<()> {
    let canvas = el("#graph-canvas")?;
    let filter = value("#graph-folder");
    MAP.with_borrow_mut(|g|{
g.followers.clear();
let mut groups=Vec::<(&str,Vec<(&str,&str)>)>::new();
let mut indices=HashMap::new();
let mut neighbors=std::collections::HashSet::new();
for e in &g.edges{
 if e["a"]==g.anchor{neighbors.insert(f(e,"b"));}else if e["b"]==g.anchor{neighbors.insert(f(e,"a"));}
}
for n in &g.nodes {
 let (folder,id)=(f(n,"folder"),f(n,"id"));
 if (filter=="*"||filter==format!("={folder}"))&&(!g.near||id==g.anchor||neighbors.contains(id)){
 let i=*indices.entry(folder).or_insert_with(||{groups.push((folder,vec![]));groups.len()-1});
 groups[i].1.push((id,f(n,"title")));
 }
}
let rect=canvas.get_bounding_client_rect();
let mut map=layout::Layout::pack(groups,rect.width()<620.);
let count=map.links.len();
for e in &g.edges{
 let (a,b)=(f(e,"a"),f(e,"b"));
 if map.points.contains_key(a)&&map.points.contains_key(b){map.links.push((a.into(),b.into(),true))}
}
caption("#knowledge .meta small",&format!("{} 篇笔记 · {} 条关联",count,map.links.len()-count));
g.fit=(rect.width()/map.size.0).min(rect.height()/map.size.1).clamp(0.001,1.25);
if fit{g.scale=g.fit;g.pan=(0.,0.)}
let world=el("#graph-world")?;
world.set_inner_html(&html!{svg aria-hidden="true" width="1" height="1"{
@for (a,b,strong) in &map.links{
path fill="none" stroke=(if !strong{"#aab8b0"}else if a==&g.focus||b==&g.focus{"#1956ed"}else{"#778c81"}) stroke-width=(if *strong{2.}else{1.2}) stroke-dasharray=(if *strong{"none"}else{"4 6"}) vector-effect="non-scaling-stroke"{}
}}
@for (key,title,hub) in &map.nodes{
button data-map="select" data-node=(key) title=(title) class=(if *hub{"hub"}else{"dot"}) aria-pressed=(g.focus==*key) data-near=(connected(g,key)){i{@if *hub{svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"{path d="M3 5h7l2 3h9v12H3z"{}}}}span{(title)}}}
}.into_string());
g.map = map;
cache_dom(g, &world);
render(g);
render_detail(g)?;
set(&el("[data-map=near]")?,"aria-pressed",g.near);
Ok(())
})
}
fn transform(g: &Graph) {
    if let Some(world) = find("#graph-world") {
        set(
            &world,
            "style",
            format!(
                "transform:translate3d({:.1}px,{:.1}px,0) scale({:.4})",
                g.pan.0, g.pan.1, g.scale
            ),
        )
    }
}
fn render_dirty(g: &Graph, dirty: &[String]) {
    if dirty.is_empty() {
        return;
    }
    let mut edges_seen = HashSet::new();
    for key in dirty {
        if let Some(&idx) = g.node_index.get(key)
            && let Some(btn) = g.node_els.get(idx)
        {
            let (x, y) = g.map.shifted(key, &g.offset);
            position_node(btn, x, y);
        }
        if let Some(list) = g.adj.get(key) {
            for &ei in list {
                if edges_seen.insert(ei)
                    && let Some(path) = g.path_els.get(ei)
                    && let Some((a, b, strong)) = g.map.links.get(ei)
                {
                    update_edge(path, g, a, b, *strong);
                }
            }
        }
    }
}
fn render(g: &Graph) {
    transform(g);
    show("[data-map=reset]", !g.offset.is_empty());
    for (i, (k, _, _)) in g.map.nodes.iter().enumerate() {
        if let Some(button) = g.node_els.get(i) {
            let (x, y) = g.map.shifted(k, &g.offset);
            position_node(button, x, y);
        }
    }
    for (i, (a, b, strong)) in g.map.links.iter().enumerate() {
        if let Some(path) = g.path_els.get(i) {
            update_edge(path, g, a, b, *strong);
        }
    }
}
fn animate() {
    if MAP.with_borrow_mut(|g| std::mem::replace(&mut g.frame, true)) {
        return;
    }
    GRAPH_FRAME.with(|cb| {
        let _ = win().request_animation_frame(cb.as_ref().unchecked_ref());
    });
}
fn zoom(factor: f64, (x, y): Point) {
    MAP.with_borrow_mut(|g| {
        if g.drag.is_some() {
            return;
        }
        let next = (g.scale * factor).clamp(0.45 * g.fit, (3. * g.fit).max(1.6));
        g.pan = (
            x + (g.pan.0 - x) * next / g.scale,
            y + (g.pan.1 - y) * next / g.scale,
        );
        g.scale = next;
        transform(g)
    });
}
fn fit_view() -> Outcome<()> {
    let rect = el("#graph-canvas")?.get_bounding_client_rect();
    MAP.with_borrow_mut(|g| {
        g.followers.clear();
        g.scale = g.fit;
        g.pan = (0., 0.);
        if !g.offset.is_empty() && !g.map.nodes.is_empty() {
            let (mut left, mut top, mut right, mut bottom) = (
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            );
            for k in g.map.points.keys() {
                let (x, y) = g.map.shifted(k, &g.offset);
                left = left.min(x - 90.);
                right = right.max(x + 90.);
                top = top.min(y - 40.);
                bottom = bottom.max(y + 90.)
            }
            g.scale = (rect.width() / (right - left))
                .min(rect.height() / (bottom - top))
                .min(1.25);
            g.pan = (
                -(left + right) * g.scale / 2.,
                -(top + bottom) * g.scale / 2.,
            );
        }
        transform(g)
    });
    Ok(())
}
pub(super) async fn action(b: &Element) -> Outcome<()> {
    let op = attr(b, "data-map");
    let key = attr(b, "data-node");
    match op.as_str() {
        "plus" => zoom(1.25, (0., 0.)),
        "minus" => zoom(0.8, (0., 0.)),
        "fit" => fit_view()?,
        "reset" => {
            MAP.with_borrow_mut(|g| g.offset.clear());
            draw(true)?
        }
        "near" => {
            MAP.with_borrow_mut(|g| {
                g.anchor = g.focus.clone();
                g.near = !g.near
            });
            el("#graph-folder")?
                .dyn_into::<HtmlSelectElement>()?
                .set_value("*");
            draw(true)?
        }
        "select" => {
            if let Some(folder) = key.strip_prefix("folder:") {
                let sel = el("#graph-folder")?.dyn_into::<HtmlSelectElement>()?;
                sel.set_value(&format!("={folder}"));
                sel.dispatch_event(&Event::new("change")?)?;
            } else {
                let outside = b.closest("#graph-world")?.is_none();
                let reset = MAP.with_borrow_mut(|g| {
                    g.focus = key.clone();
                    if !g.map.points.contains_key(&key) {
                        g.near = false;
                        return true;
                    }
                    if outside || g.scale < 0.65 {
                        let (x, y) = g.map.shifted(&key, &g.offset);
                        g.scale = g.scale.max(0.9);
                        g.pan = (-x * g.scale, -y * g.scale);
                    }
                    false
                });
                if reset {
                    el("#graph-folder")?
                        .dyn_into::<HtmlSelectElement>()?
                        .set_value("*")
                }
                if outside {
                    assign("#graph-search", "");
                    show("#graph-matches", false)
                }
                if reset {
                    draw(true)?
                } else {
                    MAP.with_borrow(|g| {
                        highlight_in_place(g);
                        transform(g);
                        let _ = render_detail(g);
                    });
                }
            }
        }
        "link" | "unlink" => {
            let other = if op == "link" {
                value("#graph-other")
            } else {
                key
            };
            if other.is_empty() {
                return Err("请选择笔记".into());
            }
            let id = MAP.with_borrow(|g| g.focus.clone());
            collection(
                "learn",
                json!({"id":id,"other":other,"type":"link","enabled":op=="link"}),
            )
            .await?;
            MAP.with_borrow_mut(|g| {
                if op == "link" {
                    g.edges.push(json!({"a":id,"b":other}))
                } else {
                    g.edges.retain(|e| {
                        !(e["a"] == id && e["b"] == other || e["a"] == other && e["b"] == id)
                    })
                }
            });
            draw(false)?
        }
        _ => {}
    }
    Ok(())
}
pub(super) fn init() -> Outcome<()> {
    let Some(graph) = find("#knowledge") else {
        return Ok(());
    };
    let nodes = data(&el("#notes-host")?, "data-nodes");
    MAP.set(Graph {
        focus: f(&nodes[0], "id").to_owned(),
        nodes: list(&nodes).to_vec(),
        edges: list(&data(&graph, "data-edges")).to_vec(),
        scale: 1.,
        instant: win()
            .match_media("(prefers-reduced-motion: reduce)")?
            .is_some_and(|m| m.matches()),
        ..Graph::default()
    });
    draw(true)?;
    listen(el("#graph-folder")?.as_ref(), "change", |_| {
        MAP.with_borrow_mut(|g| {
            g.near = false;
            let folder = value("#graph-folder");
            if folder != "*"
                && !g
                    .nodes
                    .iter()
                    .any(|n| n["id"] == g.focus && format!("={}", f(n, "folder")) == folder)
                && let Some(n) = g
                    .nodes
                    .iter()
                    .find(|n| format!("={}", f(n, "folder")) == folder)
            {
                g.focus = f(n, "id").to_owned()
            }
        });
        let _ = draw(true);
    })?;
    listen(el("#graph-search")?.as_ref(), "input", |_| {
        let s = value("#graph-search").to_lowercase();
        show("#graph-matches", !s.is_empty());
        if let Some(m) = find("#graph-matches") {
            MAP.with_borrow(|g|m.set_inner_html(&html!{@for n in g.nodes.iter().filter(|n|format!("{} {}",f(n,"title"),f(n,"folder")).to_lowercase().contains(s.trim())).take(15){button data-map="select" data-node=(f(n,"id")){(f(n,"title"))}}}.into_string()))
        }
    })?;
    let canvas = el("#graph-canvas")?;
    listen(&canvas, "wheel", |e| {
        if let Some(w) = e.dyn_ref::<web_sys::WheelEvent>() {
            e.prevent_default();
            if let Some(c) = find("#graph-canvas") {
                let r = c.get_bounding_client_rect();
                zoom(
                    if w.delta_y() > 0. { 0.87 } else { 1.15 },
                    (
                        w.client_x() as f64 - r.left() - r.width() / 2.,
                        w.client_y() as f64 - r.top() - r.height() / 2.,
                    ),
                )
            }
        }
    })?;
    listen(&canvas, "pointerdown", |e| {
        let Some(p) = e.dyn_ref::<web_sys::PointerEvent>() else {
            return;
        };
        if p.button() != 0 || !p.is_primary() {
            return;
        }
        let key = target(&e)
            .and_then(|t| t.closest("[data-node]").ok().flatten())
            .map(|t| attr(&t, "data-node"))
            .unwrap_or_default();
        MAP.with_borrow_mut(|g| {
            g.pointer = p.pointer_id();
            g.last = 0.;
            g.delta = (0., 0.);
            g.followers = if key.is_empty() {
                vec![]
            } else {
                layout::followers(&key, &g.map, &g.offset)
            };
            if let Some(t) =
                target(&e).and_then(|t| t.closest("[data-node],#graph-canvas").ok().flatten())
            {
                let _ = t.set_pointer_capture(p.pointer_id());
            }
            let base = if key.is_empty() {
                g.pan
            } else {
                g.offset.get(&key).copied().unwrap_or_default()
            };
            g.drag = Some((key, (p.client_x() as f64, p.client_y() as f64), base));
            g.moved = false;
        })
    })?;
    listen(&win(), "pointermove", |e| {
        let Some(p) = e.dyn_ref::<web_sys::PointerEvent>() else {
            return;
        };
        if MAP.with_borrow_mut(|g| {
            if p.pointer_id() != g.pointer {
                return false;
            }
            let Some((key, start, base)) = &g.drag else {
                return false;
            };
            let (x, y) = (p.client_x() as f64 - start.0, p.client_y() as f64 - start.1);
            if !g.moved && x.hypot(y) < 4. {
                return false;
            }
            g.moved = true;
            if key.is_empty() {
                g.pan = (base.0 + x, base.1 + y);
                transform(g);
                return false;
            } else {
                g.delta = (x / g.scale, y / g.scale);
                g.offset
                    .insert(key.clone(), (base.0 + x / g.scale, base.1 + y / g.scale));
            }
            true
        }) {
            animate();
        }
    })?;
    listen(&canvas, "click", |e| {
        if MAP.with_borrow(|g| g.moved)
            && e.dyn_ref::<web_sys::MouseEvent>()
                .is_some_and(|m| m.detail() != 0)
        {
            e.prevent_default();
            e.stop_propagation()
        }
    })?;
    for name in ["pointerup", "pointercancel", "lostpointercapture"] {
        listen(&win(), name, |e| {
            MAP.with_borrow_mut(|g| {
                if e.dyn_ref::<web_sys::PointerEvent>()
                    .is_some_and(|p| p.pointer_id() == g.pointer)
                {
                    g.drag = None
                }
            })
        })?
    }
    listen(&win(), "resize", |_| {
        if let Some(id) = RESIZE_TIMER.replace(None) {
            win().clear_timeout_with_handle(id);
        }
        RESIZE_CB.with(|cb| {
            if let Ok(id) = win().set_timeout_with_callback_and_timeout_and_arguments_0(
                cb.as_ref().unchecked_ref(),
                120,
            ) {
                RESIZE_TIMER.set(Some(id));
            }
        });
    })?;
    listen(&doc(), "keydown", |e| {
        let Some(k) = e.dyn_ref::<KeyboardEvent>() else {
            return;
        };
        if k.is_composing() {
            return;
        }
        if target(&e).is_some_and(|t| t.id() == "graph-search")
            && !value("#graph-search").is_empty()
        {
            if k.key() == "Escape" {
                e.prevent_default();
                assign("#graph-search", "");
                show("#graph-matches", false);
                return;
            }
            if k.key() == "Enter"
                && let Some(b) = find("#graph-matches button")
            {
                b.unchecked_into::<HtmlElement>().click()
            }
        }
        if k.key() == "Escape" {
            go("/notes?overview")
        }
    })
}
