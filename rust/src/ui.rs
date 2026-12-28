//! Renderer-independent UI. Slots are host components (a page, an icon or a
//! browser observer). Actions are identifiers, never executable markup.
#[cfg(feature = "server")]
pub mod admin;
#[cfg(feature = "web")]
pub mod blog;
#[cfg(feature = "web")]
pub mod day;
#[cfg(feature = "panels")]
pub mod discover;
#[cfg(feature = "web")]
pub mod hero;
#[cfg(feature = "panels")]
pub mod notifications;
#[cfg(feature = "planner")]
pub mod overview;
#[cfg(feature = "server")]
pub mod reading;
#[cfg(feature = "web")]
pub mod results;
#[cfg(feature = "panels")]
pub mod shop;
#[cfg(feature = "web")]
pub mod workspace;
use crate::Reply;
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Serialize)]
#[serde(untagged)]
enum Node {
    Slot {
        slot: String,
    },
    Text(String),
    Element {
        tag: &'static str,
        props: Value,
        children: Vec<Node>,
    },
}
fn slot(name: &str) -> Node {
    Node::Slot { slot: name.into() }
}
fn text(value: &str) -> Node {
    Node::Text(value.into())
}
fn element(tag: &'static str, props: Value, children: Vec<Node>) -> Node {
    Node::Element {
        tag,
        props,
        children,
    }
}
fn block(css: &str, children: Vec<Node>) -> Node {
    element("div", json!({"className":css}), children)
}
fn label(tag: &'static str, css: &str, value: &str) -> Node {
    element(tag, json!({"className":css}), vec![text(value)])
}
fn tree(nodes: Vec<Node>) -> Reply {
    serde_json::to_value(nodes).map_err(|_| "页面生成失败")
}

#[cfg(feature = "web")]
pub fn shell(state: &Value) -> Reply {
    let path = state.as_str().unwrap_or("/");
    if matches!(path, "/notes" | "/study") {
        return tree(vec![slot("page")]);
    }
    let work = path
        .strip_prefix("/work/")
        .and_then(|s| s.split('/').next())
        .filter(|s| !s.is_empty());
    let pdf = work.is_some_and(|slug| path == format!("/work/{slug}/pdf"));
    if pdf
        || [
            "/admin",
            "/dashboard/new",
            "/dashboard/edit",
            "/skills/research",
        ]
        .iter()
        .any(|s| path.starts_with(s))
    {
        return tree(vec![block("min-h-screen", vec![slot("page")])]);
    }
    let reader = path
        .strip_prefix("/blog/")
        .is_some_and(|s| !s.is_empty() && !s.starts_with('/'));
    let css = if work.is_some() || reader {
        "min-h-screen flex flex-col"
    } else if matches!(path, "/study/questions" | "/study/questions/experiments") {
        "min-h-screen flex flex-col overflow-x-clip"
    } else {
        "min-h-screen flex flex-col overflow-x-hidden"
    };
    let mut children = vec![
        slot("nav"),
        element(
            "main",
            json!({"className":"relative z-10 flex-1"}),
            vec![slot("page")],
        ),
        slot("sentinel"),
        slot("footer"),
    ];
    if work.is_none() {
        children.push(slot("top"))
    }
    tree(vec![element(
        "div",
        json!({"className":css,"style":{"background":if reader{"#fff"}else{"#FAFAF8"}}}),
        children,
    )])
}

#[cfg(feature = "web")]
pub fn nav(state: &Value) -> Reply {
    let items = super::web::navigation(state)?;
    let dark = state["dark"] == true;
    let mobile = state["mobile"] == true;
    let mut links = vec![];
    for item in items.as_array().unwrap() {
        let active = item["active"] == true;
        let label = text(item["label"].as_str().unwrap());
        let (class, nodes) = if mobile {
            let color = if active {
                "bg-blue-50 text-blue-600"
            } else {
                "text-gray-700 hover:bg-blue-50 hover:text-blue-700 active:bg-blue-100"
            };
            let marker = if active {
                element(
                    "span",
                    json!({"className":"w-1.5 h-1.5 rounded-full bg-blue-600"}),
                    vec![],
                )
            } else {
                slot("chevron")
            };
            (
                format!(
                    "flex items-center justify-between px-3 py-3 rounded-xl text-sm font-bold transition-colors {color}"
                ),
                vec![
                    element("span", json!({"className":"capitalize"}), vec![label]),
                    marker,
                ],
            )
        } else {
            let color = match (dark, active) {
                (true, true) => "nav-option-dark text-white",
                (true, false) => "nav-option-dark text-white/65 hover:text-white",
                (false, true) => "text-gray-900",
                (false, false) => "text-gray-600 hover:text-gray-900",
            };
            let mut nodes = vec![label];
            if active {
                nodes.push(element("span",json!({"className":"absolute bottom-0 left-0 right-0 h-0.5 bg-blue-600 rounded-full"}),vec![]))
            }
            (
                format!(
                    "nav-option whitespace-nowrap capitalize text-xs font-black tracking-widest py-2 {color}"
                ),
                nodes,
            )
        };
        let mut attrs = json!({"href":item["href"],"className":class});
        if active {
            attrs["aria-current"] = "page".into()
        }
        if mobile {
            attrs["action"] = "close".into()
        }
        links.push(element("link", attrs, nodes))
    }
    tree(links)
}

#[cfg(feature = "web")]
pub fn learning(state: &Value) -> Reply {
    let tabs = super::web::desk_tabs(state)?;
    let mut buttons = vec![];
    for tab in tabs.as_array().unwrap() {
        let mut attrs = json!({"action":tab["destination"],"key":tab["key"]});
        if tab["active"] == true {
            attrs["aria-current"] = "page".into()
        }
        buttons.push(element(
            "button",
            attrs,
            vec![
                slot(tab["key"].as_str().unwrap()),
                text(tab["label"].as_str().unwrap()),
            ],
        ));
    }
    tree(vec![element(
        "nav",
        json!({"aria-label":"学习导航"}),
        buttons,
    )])
}

#[cfg(feature = "web")]
pub fn search(state: &Value) -> Reply {
    if let Some(error) = state["error"].as_str().filter(|s| !s.is_empty()) {
        return tree(vec![element(
            "div",
            json!({"role":"alert","className":"py-12 text-center text-red-600"}),
            vec![
                element("p", json!({}), vec![text(error)]),
                element(
                    "button",
                    json!({"className":"mt-3 text-sm underline","action":"retry"}),
                    vec![text("重新搜索")],
                ),
            ],
        )]);
    }
    let loading = state["loading"] == true;
    if state["searched"] != true {
        if loading {
            return tree(vec![]);
        }
        let choices=["Next.js","AI Agent","TypeScript","自动化","Rust"].into_iter().map(|label|element("button",
            json!({"action":label,"className":"text-xs text-gray-500 bg-gray-50 hover:bg-gray-100 px-3 py-1.5 rounded-full transition-colors"}),vec![text(label)])).collect();
        return tree(vec![block(
            "flex flex-col items-center py-20 gap-4 text-gray-400",
            vec![
                slot("search"),
                element(
                    "p",
                    json!({"className":"text-sm"}),
                    vec![text("输入关键词开始搜索")],
                ),
                block("flex flex-wrap gap-2 justify-center max-w-md", choices),
            ],
        )]);
    }
    let tabs = super::web::search_tabs(&state["counts"])?;
    let mut buttons = vec![];
    for tab in tabs.as_array().unwrap() {
        let label = tab["label"].as_str().unwrap();
        let count = tab["count"].to_string();
        let active = state["kind"] == tab["key"];
        let (button, number) = if active {
            ("bg-gray-900 text-white", "ml-1.5 text-gray-300")
        } else {
            ("text-gray-500 hover:bg-gray-100", "ml-1.5 text-gray-400")
        };
        buttons.push(element("button",json!({
          "role":"tab","aria-label":format!("{label} {}",if loading{"搜索中"}else{&count}),
          "aria-selected":active,"action":tab["key"],"className":format!("shrink-0 px-3 py-1.5 rounded-lg text-xs font-bold transition-all {button}")
        }),vec![text(label),element("span",json!({"className":number}),vec![text(if loading{"…"}else{&count})])]));
    }
    let status = state["total"]
        .as_u64()
        .map_or_else(|| "搜索中…".to_owned(), |n| format!("共 {n} 条结果"));
    tree(vec![
        element(
            "div",
            json!({"role":"tablist","aria-label":"搜索分类","className":"flex items-center gap-2 mb-6 border-b border-gray-100 pb-3 overflow-x-auto"}),
            buttons,
        ),
        block(
            "flex flex-wrap items-center justify-between gap-3 mb-6 text-sm text-gray-500",
            vec![
                element("span", json!({"role":"status"}), vec![text(&status)]),
                slot("sort"),
            ],
        ),
    ])
}

#[cfg(all(test, feature = "web"))]
mod tests {
    use super::*;
    #[test]
    fn shell_slots() {
        for path in ["/study", "/notes"] {
            assert_eq!(shell(&json!(path)).unwrap(), json!([{"slot":"page"}]))
        }
        assert_eq!(
            shell(&json!("/work/a/pdf")).unwrap()[0]["children"][0]["slot"],
            "page"
        );
        assert_eq!(
            shell(&json!("/work/a")).unwrap()[0]["children"]
                .as_array()
                .unwrap()
                .len(),
            4
        );
        assert_eq!(
            shell(&json!("/blog/a")).unwrap()[0]["props"]["style"]["background"],
            "#fff"
        );
    }
}
