//! Keep each prepared panel mounted under the same key when navigation,
// connectivity or readiness changes. The host retains refs and editor state.
use super::*;

fn bank(view: &str) -> bool {
    matches!(view, "bank" | "practice" | "mistakes")
}
pub fn navigate(s: &Value) -> Reply {
    let view = crate::desk::view(s["next"].as_str().unwrap_or_default());
    let url = if view == "home" {
        String::from("/study")
    } else {
        format!("/study?view={view}")
    };
    Ok(json!({"url":url,"refresh":view!="home"&&s["current"]!=view,"bank":bank(view)}))
}
fn alert(message: &str, action: &str, caption: &str) -> Node {
    element(
        "p",
        json!({"key":action,"role":"alert"}),
        vec![
            text(message),
            element("button", json!({"action":action}), vec![text(caption)]),
        ],
    )
}
fn status(message: &str) -> Node {
    element(
        "p",
        json!({"role":"status","key":message}),
        vec![text(message)],
    )
}
fn panel(name: &str, css: Option<&str>, visible: bool) -> Node {
    element(
        "div",
        json!({"key":name,"className":css,"hidden":!visible}),
        vec![slot(name)],
    )
}

pub fn render(s: &Value) -> Reply {
    let style = |key: &str| s["classes"][key].as_str().unwrap_or_default();
    let view = crate::desk::view(s["current"].as_str().unwrap_or_default());
    let active = bank(view);
    let history = element(
        "button",
        json!({"action":"history","aria-label":"历史记录","title":"历史记录"}),
        vec![
            slot("historyIcon"),
            element("span", json!({}), vec![text("历史记录")]),
        ],
    );
    let back = element(
        "link",
        json!({"href":"/","aria-label":"返回博客","title":"返回博客"}),
        vec![
            slot("back"),
            element("span", json!({}), vec![text("返回博客")]),
        ],
    );
    let header = element(
        "header",
        json!({"className":style("bar")}),
        vec![
            block(
                style("brand"),
                vec![slot("logo"), element("span", json!({}), vec![text("知屿")])],
            ),
            slot("navigation"),
            block(style("utilities"), vec![history, back]),
        ],
    );
    let mut panels = vec![];
    if s["failed"] == true {
        panels.push(alert(
            "关联和刷题统计暂未同步，联网后将自动重试。",
            "refresh",
            "重试",
        ))
    }
    if view != "home"
        && let Some(error) = s["error"].as_str().filter(|e| !e.is_empty())
    {
        panels.push(alert(&format!("笔记读取失败 · {error} "), "retry", "重试"))
    }
    panels.push(panel("tasks", Some(style("tasks")), view == "home"));
    let mut visited_notes = false;
    let mut visited_bank = false;
    for item in s["seen"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        visited_notes |= item == "notes";
        visited_bank |= bank(item);
    }
    if visited_notes || s["prepared"] == true && s["notesReady"] == true {
        panels.push(panel(
            "notebook",
            Some(style("notesFrame")),
            view == "notes",
        ))
    }
    if s["ready"] == true && (visited_bank || s["prepared"] == true && s["bankReady"] == true) {
        panels.push(panel("questions", None, active))
    }
    if active {
        match s["ready"].as_bool() {
            None => panels.push(status("正在打开题库…")),
            Some(false) => panels.push(alert("题库暂时不可用。", "reload", "重新加载")),
            Some(true) if s["stale"] == true => panels.push(status("正在使用本地题库，暂未同步。")),
            _ => {}
        }
    }
    let main = element(
        "main",
        json!({"className":style("content"),"data-view":view}),
        panels,
    );
    tree(vec![block(
        style("shell"),
        vec![header, main, slot("dialogs")],
    )])
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retains_hidden_task_editor() {
        let input =
            json!({"current":"notes","seen":["home","notes","bank"],"ready":true,"failed":true});
        let tree = render(&input).unwrap();
        let items = &tree[0]["children"][1]["children"];
        for (index, name, hidden) in [
            (1, "tasks", true),
            (2, "notebook", false),
            (3, "questions", true),
        ] {
            assert_eq!(items[index]["props"]["key"], name);
            assert_eq!(items[index]["props"]["hidden"], hidden);
        }
        assert_eq!(
            navigate(&json!({"next":"mistakes","current":"notes"})).unwrap()["url"],
            "/study?view=mistakes"
        );
    }
}
