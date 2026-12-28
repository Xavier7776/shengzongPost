//! The overview only receives the visible summary, never a full notebook.
use super::*;
fn field<'a>(s: &'a Value, k: &str) -> &'a str {
    s[k].as_str().unwrap_or_default()
}
fn number(d: &Value, k: &str) -> String {
    d[k].as_u64().map_or("–".into(), |v| v.to_string())
}
fn plain(tag: &'static str, content: Vec<Node>) -> Node {
    element(tag, json!({}), content)
}
fn button(action: &str, busy: bool, children: Vec<Node>) -> Node {
    element("button", json!({"action":action,"disabled":busy}), children)
}
fn stat(
    id: &str,
    action: &str,
    title: &str,
    name: &str,
    count: String,
    total: Option<String>,
) -> Node {
    let mut parts = vec![text(&count)];
    if let Some(v) = total {
        parts.push(plain("small", vec![text(&format!(" / {v}"))]))
    }
    element(
        "button",
        json!({"action":action,"title":title,"key":id}),
        vec![
            plain("span", vec![text(name), slot(id)]),
            plain("strong", parts),
        ],
    )
}
fn list<'a>(d: &'a Value, k: &str) -> &'a [Value] {
    d[k].as_array().map_or(&[], Vec::as_slice)
}
pub fn render(s: &Value) -> Reply {
    let d = &s["data"];
    let css = |k: &str| field(&s["styles"], k);
    let busy = s["busy"] == true;
    let ai = s["ai"] == true;
    let generating = s["generating"] == true;
    let locked = busy || generating || s["saving"] == true;
    let view = field(s, "view");
    let mut page = vec![block(
        css("intro"),
        vec![
            plain(
                "div",
                vec![
                    plain("small", vec![slot("calendar"), text(field(s, "date"))]),
                    plain("h1", vec![text("今日学习")]),
                ],
            ),
            element(
                "button",
                json!({"className":s["primary"],"action":"review","disabled":busy}),
                vec![text("开始复习"), slot("arrow")],
            ),
        ],
    )];
    let path = list(d, "path");
    let weak = list(d, "weak");
    let covered = d["covered"].as_u64().unwrap_or_default();
    let count = |n: usize| {
        if d.is_null() {
            "–".into()
        } else {
            n.to_string()
        }
    };
    page.push(block(
        css("stats"),
        vec![
            stat(
                "book",
                "browse",
                "打开全部笔记",
                "笔记总数",
                number(s, "count"),
                None,
            ),
            stat(
                "completed",
                "review",
                "查看今日计划",
                "今日已练",
                number(d, "completed"),
                Some(number(d, "goal")),
            ),
            stat(
                "due",
                "review",
                "打开复习",
                "待复习",
                number(d, "due"),
                None,
            ),
            stat(
                "route",
                "学习路径",
                "查看学习路径",
                "路径进度",
                count(path.iter().filter(|n| n["done"] == true).count()),
                Some(count(path.len())),
            ),
        ],
    ));
    if s["shortcuts"] == true {
        page.push(element(
            "nav",
            json!({"aria-label":"常用功能","className":css("quick")}),
            vec![slot("shortcuts")],
        ))
    }
    let error = field(s, "error");
    if !error.is_empty() {
        page.push(element(
            "p",
            json!({"role":"alert","className":s["errorStyle"]}),
            vec![text(error), button("retry", false, vec![text("重试")])],
        ))
    }
    let tabs = ["知识总结", "薄弱点", "学习路径"]
        .into_iter()
        .map(|v| {
            let mut children = vec![text(v)];
            if v == "薄弱点" && !weak.is_empty() {
                children.push(plain("small", vec![text(&weak.len().to_string())]))
            }
            element(
                "button",
                json!({"action":v,"aria-pressed":view==v}),
                children,
            )
        })
        .collect();
    let mut header = vec![element("nav", json!({"aria-label":"学习概览"}), tabs)];
    if ai && view != "薄弱点" {
        let caption = if generating {
            "生成中"
        } else if !field(s, "generated").is_empty() {
            "重新生成"
        } else {
            "AI 生成"
        };
        header.push(block(css("actions"),vec![
            element("button",json!({"role":"switch","aria-checked":s["auto"],"title":"笔记更新后，在学习主页自动生成总结","action":"enable"}),
                vec![text("自动总结"),plain("i",vec![])]),
            element("button",json!({"action":"refresh","title":"生成知识总结和学习路径","disabled":locked || covered==0}),
                vec![slot(if generating{"spinner"}else{"refresh"}),text(caption)])
        ]))
    }
    let mut section = vec![plain("header", header)];
    if d.is_null() {
        if error.is_empty() {
            section.push(element(
                "p",
                json!({"className":css("note"),"role":"status"}),
                vec![text("正在整理笔记…")],
            ))
        }
    } else {
        match view {
            "知识总结" => {
                if covered == 0 {
                    section.push(block(
                        css("empty"),
                        vec![
                            text("写一段笔记或粘贴截图，提炼知识要点。"),
                            plain(
                                "div",
                                vec![
                                    button("create", busy, vec![text("写笔记")]),
                                    button("upload", false, vec![text("上传截图")]),
                                ],
                            ),
                        ],
                    ))
                }
                for (i, p) in list(d, "points").iter().enumerate() {
                    let mut children = vec![
                        plain("small", vec![text(&format!("{:02}", i + 1))]),
                        plain(
                            "div",
                            vec![
                                plain("b", vec![text(field(p, "title"))]),
                                plain("p", vec![text(field(p, "point"))]),
                            ],
                        ),
                    ];
                    if let Some(src) = s["covers"][i].as_str() {
                        children.push(element(
                            "img",
                            json!({"className":css("cover"),"src":src,"alt":"","loading":"lazy"}),
                            vec![],
                        ))
                    }
                    children.push(slot("chevron"));
                    section.push(element("button",json!({"action":format!("point/{i}"),"className":css("point"),"disabled":busy}),children))
                }
                if covered > 0 {
                    let generated = field(s, "generated");
                    let label_text = if generated.is_empty() {
                        "原文摘录".into()
                    } else {
                        format!("AI 总结 · {generated}")
                    };
                    section.push(label("p", css("note"), &label_text))
                }
            }
            "薄弱点" => {
                section.push(label(
                    "p",
                    css("note"),
                    &format!("近 30 天 · 已练 {} 题", number(d, "reviewed")),
                ));
                if weak.is_empty() {
                    let note = if d["reviewed"] == 0 {
                        "完成自测并评分后，这里会显示需要巩固的知识点。"
                    } else {
                        "近期没有持续薄弱的题目。"
                    };
                    section.push(block(
                        css("empty"),
                        vec![
                            text(note),
                            button("review", busy, vec![text("去复习"), slot("arrow")]),
                        ],
                    ))
                }
                for (i, w) in weak.iter().enumerate() {
                    let grade = match field(w, "last") {
                        "again" => "忘了",
                        "hard" => "模糊",
                        _ => "待巩固",
                    };
                    let stats = format!(
                        "{} · 最近 {} 次有 {} 次未掌握",
                        field(w, "title"),
                        number(w, "total"),
                        number(w, "struggles")
                    );
                    section.push(element("button",json!({"action":format!("weak/{i}"),"className":css("weak"),"disabled":busy}),vec![
                    plain("div",vec![plain("b",vec![text(field(w,"question"))]),plain("p",vec![text(&stats)])]),
                    plain("em",vec![text(grade)]),slot("chevron")]))
                }
            }
            "学习路径" => {
                if path.is_empty() {
                    section.push(label(
                        "div",
                        css("empty"),
                        "保存第一篇笔记后，这里会推荐下一步练习。",
                    ))
                }
                for (i, p) in path.iter().enumerate() {
                    let done = p["done"] == true;
                    let title = field(p, "title");
                    let toggle =
                        format!("{} · {title}", if done { "取消完成" } else { "标记完成" });
                    section.push(element("div",json!({"className":css("step"),"data-done":done,"key":p["id"]}),vec![
                    element("button",json!({"action":format!("mark/{i}"),"title":toggle,"aria-pressed":done,"disabled":locked}),vec![slot(if done{"check"}else{"circle"})]),
                    button(&format!("step/{i}"),busy,vec![plain("div",vec![
                        // Keep numbering and title in separate text nodes for CJK shaping.
                        plain("b",vec![text(&(i+1).to_string()),text(". "),text(title)]),
                        plain("p",vec![text(field(p,"task"))]),plain("small",vec![text(field(p,"reason"))])
                    ]),slot("chevron")])
                ]))
                }
            }
            _ => {}
        }
    }
    if view != "薄弱点" && ai && covered > 0 {
        section.push(label(
            "p",
            css("privacy"),
            &format!(
                "生成时会将最多 {covered} 篇笔记的标题、目录、片段和相关薄弱题发送给 DeepSeek。"
            ),
        ))
    }
    page.push(plain("section", section));
    tree(vec![block(css("page"), page)])
}
