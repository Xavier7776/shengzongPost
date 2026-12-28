use super::learn::{data, f, list};
use super::*;
use maud::html;
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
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
}
thread_local! {static MAP:RefCell<Graph>=RefCell::new(Graph::default());}
fn connected(g: &Graph, id: &str) -> bool {
    g.edges
        .iter()
        .any(|e| e["a"] == g.focus && e["b"] == id || e["b"] == g.focus && e["a"] == id)
}
fn draw(fit: bool) -> Outcome<()> {
    let canvas = el("#graph-canvas")?;
    let filter = value("#graph-folder");
    MAP.with_borrow_mut(|g|{
let mut groups:BTreeMap<&str,Vec<&Value>>=BTreeMap::new();
for n in &g.nodes{if (filter=="*"||n["folder"]==filter)&&(!g.near||n["id"]==g.focus||connected(g,f(n,"id"))){groups.entry(f(n,"folder")).or_default().push(n)}}
let mut layout:HashMap<String,Point>=HashMap::new();let mut items=vec![];let mut links=vec![];
let mut top=0.;
for (folder,group) in groups{
let hub=format!("folder:{folder}");let rows=group.len().div_ceil(4) as f64;
let (x,y)=g.offset.get(&hub).copied().unwrap_or_default();
layout.insert(hub.clone(),(x,top+y));items.push((hub.clone(),if folder.is_empty(){"未分类"}else{folder},true));
let cols=group.len().min(4) as f64;
for (i,n) in group.into_iter().enumerate(){
let id=f(n,"id");let (x,y)=g.offset.get(id).copied().unwrap_or_default();
layout.insert(id.into(),((i%4) as f64*182.-(cols-1.)*91.+x,top+104.+(i/4) as f64*105.+y));
items.push((id.to_string(),f(n,"title"),false));links.push((hub.clone(),id.into(),false))
}
top+=rows*105.+147.
}
for e in &g.edges{links.push((f(e,"a").to_owned(),f(e,"b").to_owned(),true))}
if fit{
let mut bounds=(0f64,0f64,0f64,0f64);for &(x,y) in layout.values(){bounds=(bounds.0.min(x-90.),bounds.1.min(y-35.),bounds.2.max(x+90.),bounds.3.max(y+77.))}
let rect=canvas.get_bounding_client_rect();g.scale=(rect.width()/(bounds.2-bounds.0)).min(rect.height()/(bounds.3-bounds.1)).clamp(0.12,1.2);
g.pan=(-(bounds.0+bounds.2)*0.5*g.scale,-(bounds.1+bounds.3)*0.5*g.scale)
}
let world=el("#graph-world")?;
set(&world,"style",format!("transform:translate({}px,{}px) scale({})",g.pan.0,g.pan.1,g.scale));
world.set_inner_html(&html!{svg aria-hidden="true"{
@for (a,b,strong) in links{@if let (Some(p),Some(q))=(layout.get(&a),layout.get(&b)){line x1=(p.0) y1=(p.1) x2=(q.0) y2=(q.1) stroke=(if strong{"#526a60"}else{"#94a79d"}) stroke-width=(if strong{2}else{1}) stroke-dasharray=(if strong{"none"}else{"5 5"}){}}}}
@for (key,title,hub) in items{
@let point=layout[&key];button data-map="select" data-node=(key) class=(if hub{"hub"}else{"dot"}) aria-pressed=(g.focus==key) data-near=(connected(g,&key)) style=(format!("left:{}px;top:{}px",point.0,point.1)){i{@if hub{"▤"}}span{(title)}}}
}.into_string());
if let Some(current)=g.nodes.iter().find(|n|n["id"]==g.focus){
el("#graph-detail")?.set_inner_html(&html!{
small{(f(current,"folder"))}h2{(f(current,"title"))}
a.primary href=(format!("/notes?id={}",g.focus)){"打开笔记 ↗"}
h3{"双向关联"}
@for n in &g.nodes{@if connected(g,f(n,"id")){div.study-row{button data-map="select" data-node=(f(n,"id")){(f(n,"title"))}button data-map="unlink" data-node=(f(n,"id")) title="取消关联"{"×"}}}}
select id="graph-other" aria-label="添加关联"{option value=""{"选择笔记"}@for n in &g.nodes{@if n["id"]!=g.focus&&!connected(g,f(n,"id")){option value=(f(n,"id")){(f(n,"title"))}}}}
button.primary data-map="link"{"添加关联"}
}.into_string())
}
set(&el("[data-map=near]")?,"aria-pressed",g.near);
Ok(())
})
}
fn zoom(factor: f64) {
    MAP.with_borrow_mut(|g| {
        let next = (g.scale * factor).clamp(0.08, 3.5);
        g.pan.0 *= next / g.scale;
        g.pan.1 *= next / g.scale;
        g.scale = next
    });
    let _ = draw(false);
}
pub(super) async fn action(b: &Element) -> Outcome<()> {
    let op = attr(b, "data-map");
    let key = attr(b, "data-node");
    match op.as_str() {
        "plus" => zoom(1.25),
        "minus" => zoom(0.8),
        "fit" => draw(true)?,
        "reset" => {
            MAP.with_borrow_mut(|g| g.offset.clear());
            draw(true)?
        }
        "near" => {
            MAP.with_borrow_mut(|g| g.near = !g.near);
            el("#graph-folder")?
                .dyn_into::<HtmlSelectElement>()?
                .set_value("*");
            draw(true)?
        }
        "select" => {
            if let Some(folder) = key.strip_prefix("folder:") {
                el("#graph-folder")?
                    .dyn_into::<HtmlSelectElement>()?
                    .set_value(folder)
            } else {
                MAP.with_borrow_mut(|g| g.focus = key);
                if b.closest("#graph-matches")?.is_some() {
                    el("#graph-folder")?
                        .dyn_into::<HtmlSelectElement>()?
                        .set_value("*");
                    assign("#graph-search", "");
                    show("#graph-matches", false)
                }
            }
            draw(b.closest("#graph-world")?.is_none() || b.class_list().contains("hub"))?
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
        ..Graph::default()
    });
    draw(true)?;
    listen(el("#graph-folder")?.as_ref(), "change", |_| {
        MAP.with_borrow_mut(|g| {
            g.near = false;
            let folder = value("#graph-folder");
            if let Some(n) = g
                .nodes
                .iter()
                .find(|n| folder == "*" || n["folder"] == folder)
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
            MAP.with_borrow(|g|m.set_inner_html(&html!{@for n in g.nodes.iter().filter(|n|f(n,"title").to_lowercase().contains(&s)).take(15){button data-map="select" data-node=(f(n,"id")){(f(n,"title"))}}}.into_string()))
        }
    })?;
    let canvas = el("#graph-canvas")?;
    listen(&canvas, "wheel", |e| {
        if let Some(w) = e.dyn_ref::<web_sys::WheelEvent>() {
            e.prevent_default();
            zoom(if w.delta_y() > 0. { 0.9 } else { 1.1 })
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
            let Some((key, start, base)) = &g.drag else {
                return false;
            };
            let (x, y) = (p.client_x() as f64 - start.0, p.client_y() as f64 - start.1);
            if !g.moved && x.abs() + y.abs() < 4. {
                return false;
            }
            g.moved = true;
            if key.is_empty() {
                g.pan = (base.0 + x, base.1 + y)
            } else {
                g.offset
                    .insert(key.clone(), (base.0 + x / g.scale, base.1 + y / g.scale));
            }
            true
        }) {
            let _ = draw(false);
        }
    })?;
    for name in ["pointerup", "pointercancel"] {
        listen(&win(), name, |_| MAP.with_borrow_mut(|g| g.drag = None))?
    }
    listen(&win(), "resize", |_| {
        let _ = draw(true);
    })?;
    listen(&doc(), "keydown", |e| {
        if e.dyn_ref::<KeyboardEvent>()
            .is_some_and(|k| k.key() == "Escape")
        {
            go("/notes")
        }
    })
}
