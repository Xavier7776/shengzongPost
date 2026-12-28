use super::{Node, block, element, label, slot, text, tree};
use crate::Reply;
use serde_json::{Value, json};

fn relative(row: &Value) -> String {
    match row["age"].as_i64().unwrap_or(i64::MAX) {
        n if n < 60 => "刚刚".into(),
        n if n < 3600 => format!("{} 分钟前", n / 60),
        n if n < 86400 => format!("{} 小时前", n / 3600),
        n if n < 2592000 => format!("{} 天前", n / 86400),
        _ => row["date"].as_str().unwrap_or_default().to_owned(),
    }
}

fn item(row: &Value) -> Node {
    let (icon, bg) = match row["type"].as_str() {
        Some("comment_reply") => ("comment", "bg-blue-50"),
        Some("article_update") => ("article", "bg-violet-50"),
        Some("points_change") => ("points", "bg-amber-50"),
        _ => ("bell", "bg-gray-100"),
    };
    let read = row["is_read"] == true;
    let (card, title) = if read {
        (
            "bg-white border-gray-100 hover:border-gray-200",
            "font-bold text-gray-600",
        )
    } else {
        (
            "bg-blue-50/40 border-blue-100 hover:border-blue-200",
            "font-black text-gray-900",
        )
    };
    let mut heading = vec![label(
        "p",
        &format!("text-sm truncate {title}"),
        row["title"].as_str().unwrap_or_default(),
    )];
    if !read {
        heading.push(element(
            "span",
            json!({"className":"flex-shrink-0 w-2 h-2 rounded-full bg-red-500"}),
            vec![],
        ))
    }
    let mut props = json!({"className":format!("group flex items-start gap-3 p-4 rounded-2xl border transition-all duration-200 cursor-pointer {card}")});
    if !read {
        props["action"] = row["id"].clone()
    }
    let content = element(
        "div",
        props,
        vec![
            block(
                &format!("flex-shrink-0 w-9 h-9 rounded-xl {bg} flex items-center justify-center"),
                vec![slot(icon)],
            ),
            block(
                "flex-1 min-w-0",
                vec![
                    block("flex items-center gap-2", heading),
                    label(
                        "p",
                        "text-xs text-gray-500 mt-1 line-clamp-2",
                        row["content"].as_str().unwrap_or_default(),
                    ),
                    label("p", "text-[11px] text-gray-300 mt-1.5", &relative(row)),
                ],
            ),
        ],
    );
    if let Some(href) = row["link"].as_str().filter(|v| !v.is_empty()) {
        element(
            "route",
            json!({"href":href,"key":row["id"],"className":"block"}),
            vec![content],
        )
    } else {
        element("div", json!({"key":row["id"]}), vec![content])
    }
}

pub fn render(state: &Value) -> Reply {
    let rows = state["rows"].as_array().ok_or("通知列表无效")?;
    let unread = rows.iter().filter(|r| r["is_read"] != true).count();
    let mut title = vec![label(
        "h1",
        "text-2xl font-black text-gray-900 tracking-tight",
        "通知中心",
    )];
    if unread > 0 {
        title.push(label("span","inline-flex items-center justify-center min-w-[20px] h-5 px-1.5 rounded-full bg-red-500 text-white text-[11px] font-bold",&unread.to_string()))
    }
    let mut header = vec![block("flex items-center gap-3", title)];
    if unread > 0 {
        let saving = state["saving"] == true;
        header.push(element("button",json!({"disabled":saving,"action":"all","className":"inline-flex items-center gap-1.5 text-xs font-bold text-gray-500 hover:text-gray-900 disabled:opacity-50 transition-colors"}),vec![slot(if saving{"saving"}else{"check"}),text("全部标记已读")]))
    }
    let mut nodes = vec![
        element(
            "route",
            json!({"href":"/","className":"inline-flex items-center gap-2 text-xs font-black tracking-widest text-gray-400 hover:text-gray-900 transition-colors mb-8"}),
            vec![slot("back"), text("返回首页")],
        ),
        block("flex items-center justify-between mb-6", header),
    ];
    if rows.is_empty() {
        nodes.push(block(
            "flex flex-col items-center justify-center py-24 text-center",
            vec![
                block(
                    "w-16 h-16 rounded-full bg-gray-100 flex items-center justify-center mb-4",
                    vec![slot("inbox")],
                ),
                label("p", "text-sm font-bold text-gray-400", "暂无通知"),
                label("p", "text-xs text-gray-300 mt-1", "新的消息会显示在这里"),
            ],
        ))
    } else {
        nodes.push(block("space-y-2", rows.iter().map(item).collect()));
        if state["more"] == true {
            let loading = state["loading"] == true;
            let content = if loading {
                vec![slot("spinner"), text("加载中")]
            } else {
                vec![text("加载更多")]
            };
            nodes.push(block("mt-6 flex justify-center",vec![element("button",json!({"action":"more","disabled":loading,"className":"inline-flex items-center gap-2 px-5 py-2.5 rounded-xl text-sm font-bold text-gray-600 bg-white border border-gray-200 hover:border-gray-300 hover:text-gray-900 disabled:opacity-50 transition-colors"}),content)]))
        }
    }
    tree(vec![block(
        "min-h-screen bg-[#FAFAF8] pt-24 pb-20 px-4",
        vec![block("max-w-2xl mx-auto", nodes)],
    )])
}

pub fn action(state: &Value) -> Reply {
    let id = state["id"].as_str().ok_or("无效通知")?;
    let path = "/api/notifications";
    Ok(match id {
        "more" => {
            let page = state["count"].as_u64().unwrap_or(0) / 20 + 1;
            json!({"url":format!("{path}?page={page}&pageSize=20"),"kind":"load"})
        }
        "all" => json!({"url":format!("{path}/read-all"),"kind":"all"}),
        _ => json!({"url":path,"kind":"one","body":{"notification_id":id}}),
    })
}
