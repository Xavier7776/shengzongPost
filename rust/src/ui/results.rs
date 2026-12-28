use super::{Node, block, element, slot, text, tree};
use crate::Reply;
use serde_json::{Value, json};

fn category(key: &str) -> &str {
    match key {
        "coding" => "编程开发",
        "research" => "学术研究",
        "creative" => "创意设计",
        "automation" => "自动化",
        "productivity" => "效率工具",
        "other" => "AI 工具",
        _ => key,
    }
}

fn card(i: usize, row: &Value) -> Result<Node, &'static str> {
    let kind = row["type"].as_str().ok_or("结果类型无效")?;
    let (label, color) = match kind {
        "post" => ("博客", "text-blue-600 bg-blue-50 border-blue-200"),
        "skill" => ("Skill", "text-violet-600 bg-violet-50 border-violet-200"),
        "gallery" => ("画廊", "text-pink-600 bg-pink-50 border-pink-200"),
        _ => return Err("结果类型无效"),
    };
    let mut header = vec![element(
        "span",
        json!({"className":format!("flex items-center gap-1 text-[10px] font-bold uppercase tracking-widest {color} border px-2 py-0.5 rounded-md")}),
        vec![slot(kind), text(label)],
    )];
    if let Some(meta) = row["meta"]
        .as_str()
        .filter(|s| !s.is_empty() && kind != "gallery")
    {
        let by = if kind == "post" {
            format!("by {meta}")
        } else {
            category(meta).to_owned()
        };
        header.push(element(
            "span",
            json!({"className":"text-[10px] text-gray-400"}),
            vec![text(&by)],
        ));
    }
    let mut content = vec![
        block("flex items-center gap-2 mb-1", header),
        element(
            "h3",
            json!({"className":"text-sm font-bold text-gray-900 break-words group-hover:text-blue-600 transition-colors mb-1"}),
            vec![slot(&format!("title{i}"))],
        ),
    ];
    if row["excerpt"] == true {
        content.push(element(
            "p",
            json!({"className":"text-xs text-gray-500 break-words line-clamp-2"}),
            vec![slot(&format!("excerpt{i}"))],
        ));
    }
    if let Some(tags) = row["tags"].as_array().filter(|t| !t.is_empty()) {
        content.push(block("flex flex-wrap gap-1 mt-2",tags.iter().take(3).filter_map(Value::as_str).map(|tag|element("span",json!({"className":"text-[10px] text-gray-400 bg-gray-50 px-1.5 py-0.5 rounded"}),vec![text(tag)])).collect()));
    }
    let mut children = vec![];
    if row["image"] == true {
        children.push(block(
            "flex-shrink-0 w-12 h-12 md:w-16 md:h-16 rounded-lg overflow-hidden bg-gray-100",
            vec![slot(&format!("image{i}"))],
        ));
    }
    children.push(block("flex-1 min-w-0", content));
    Ok(element(
        "route",
        json!({"key":format!("{kind}-{}",row["id"].as_str().unwrap_or_default()),"href":row["url"],"className":"group block bg-white border border-gray-100 rounded-xl p-4 hover:border-gray-200 hover:shadow-sm transition-all"}),
        vec![block("flex items-start gap-4", children)],
    ))
}

pub fn render(state: &Value) -> Reply {
    let rows = state["rows"].as_array().ok_or("搜索结果无效")?;
    let mut nodes = vec![];
    if !rows.is_empty() {
        nodes.push(block(
            "space-y-3",
            rows.iter()
                .enumerate()
                .map(|(i, row)| card(i, row))
                .collect::<Result<_, _>>()?,
        ));
    }
    let page = state["page"].as_u64().unwrap_or(1);
    let total = state["totalPages"].as_u64().unwrap_or(0);
    if total > 1 || page > 1 {
        let button = |label: &str, dest: u64, disabled: bool| {
            element(
                "button",
                json!({"action":dest.to_string(),"disabled":disabled,"className":"border rounded-lg px-3 py-2 disabled:opacity-40"}),
                vec![text(label)],
            )
        };
        nodes.push(element("nav",json!({"aria-label":"搜索分页","className":"flex items-center justify-center gap-3 mt-8 text-sm"}),vec![
            button("上一页",page.saturating_sub(1),page<=1),
            element("span",json!({}),vec![text(&format!("第 {page} / {total} 页"))]),
            button("下一页",page.saturating_add(1),page>=total)
        ]));
    }
    tree(nodes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_page_can_go_back() {
        let list = render(&json!({"rows":[],"page":2,"totalPages":0})).unwrap();
        let buttons = &list[0]["children"];
        assert_eq!(buttons[0]["props"]["action"], "1");
        assert_eq!(buttons[2]["props"]["disabled"], true);
    }
}
