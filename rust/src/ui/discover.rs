use super::{block, element, label, slot, text, tree};
use crate::Reply;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub fn tabs(state: &Value) -> Reply {
    let active = &state["active"];
    let main = state["group"] == "main";
    let (wrapper, base, selected, idle, options) = if main {
        (
            "flex items-center gap-2 mb-10",
            "flex items-center gap-2 text-sm font-bold px-5 py-2.5 rounded-full transition-all duration-200",
            "bg-blue-600 text-white shadow-sm",
            "bg-gray-50 text-gray-400 border border-gray-100 hover:border-blue-300 hover:text-blue-600",
            &[("skills", "AI Skills"), ("trending", "GitHub Trending")][..],
        )
    } else {
        (
            "flex items-center gap-2 mb-8 flex-wrap",
            "flex items-center gap-2 text-xs font-bold px-4 py-2 rounded-full transition-all duration-200",
            "bg-gray-900 text-white shadow-sm",
            "bg-gray-50 text-gray-400 border border-gray-100 hover:border-gray-300 hover:text-gray-600",
            &[
                ("daily", "每日热门"),
                ("weekly", "每周热门"),
                ("growth", "Star 增速"),
            ][..],
        )
    };
    let mut buttons: Vec<_> = options
        .iter()
        .map(|&(key, title)| {
            let color = if active == key { selected } else { idle };
            element(
                "button",
                json!({"action":key,"className":format!("{base} {color}")}),
                vec![slot(key), text(title)],
            )
        })
        .collect();
    if !main {
        buttons.push(block("w-px h-5 bg-gray-200 mx-1", vec![]));
        buttons.push(element("route",json!({"href":"/skills/research","className":"flex items-center gap-2 text-xs font-bold px-4 py-2 rounded-full transition-all duration-200 bg-gradient-to-r from-blue-500 to-indigo-500 text-white shadow-sm hover:shadow-md hover:scale-105"}),vec![
          slot("research"),text("深度研究"),label("span","text-[8px] font-bold px-1.5 py-0.5 bg-white/20 rounded-full text-white border border-white/30","BETA")
       ]));
    }
    tree(vec![block(wrapper, buttons)])
}

fn matches_text(row: &Value, query: &str, fields: &[&str]) -> bool {
    let includes = |v: &Value| v.as_str().is_some_and(|s| s.to_lowercase().contains(query));
    query.is_empty()
        || fields.iter().any(|&k| includes(&row[k]))
        || row["tags"]
            .as_array()
            .is_some_and(|tags| tags.iter().any(includes))
}

pub fn skills(state: &Value) -> Reply {
    let rows = state["rows"].as_array().ok_or("技能列表无效")?;
    let q = state["query"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let mut indices: Vec<_> = rows
        .iter()
        .enumerate()
        .filter_map(|(i, row)| {
            let matches = (state["category"].is_null() || row["category"] == state["category"])
                && (state["source"] == "all" || row["source_type"] == state["source"])
                && matches_text(row, &q, &["name", "description"]);
            matches.then_some(i)
        })
        .collect();
    match state["sort"].as_str() {
        Some("stars") => indices
            .sort_by_key(|&i| std::cmp::Reverse(rows[i]["stars"].as_i64().unwrap_or_default())),
        key => {
            let date = if key == Some("created_at") {
                "created_at"
            } else {
                "updated_at"
            };
            indices.sort_by(|&a, &b| rows[b][date].as_str().cmp(&rows[a][date].as_str()))
        }
    }
    Ok(json!(indices))
}

pub fn ranking(input: &Value) -> Reply {
    let mut max = 0;
    let mut top = Vec::new();
    let mut others = Vec::new();
    for (i, row) in input.as_array().ok_or("榜单无效")?.iter().enumerate() {
        max = max.max(row["stars"].as_u64().unwrap_or(0));
        if row["rank"].as_u64().is_some_and(|r| r <= 3) {
            top.push(i)
        } else {
            others.push(i)
        }
    }
    Ok(json!({"max":max,"top":top,"others":others}))
}

pub fn gallery(state: &Value) -> Reply {
    let rows = state["rows"].as_array().ok_or("图库无效")?;
    let q = state["query"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let mut indices = Vec::new();
    // Keep the first appearance as the tie breaker for category counts.
    let mut groups = BTreeMap::new();
    for (i, row) in rows.iter().enumerate() {
        let category = row["category"].as_str().unwrap_or_default();
        groups.entry(category).or_insert((0usize, i)).0 += 1;
        if state["category"] != "ALL" && state["category"] != category {
            continue;
        }
        if state["tag"].as_str().is_some_and(|t| !t.is_empty())
            && !row["tags"]
                .as_array()
                .is_some_and(|tags| tags.contains(&state["tag"]))
        {
            continue;
        }
        if matches_text(row, &q, &["title", "description", "category"]) {
            indices.push(i)
        }
    }
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by_key(|(_, (count, index))| (std::cmp::Reverse(*count), *index));
    let categories: Vec<_> = groups.into_iter().map(|(key, _)| key).collect();
    Ok(
        json!({"indices":indices,"categories":categories,"hasFilter":state["category"]!="ALL" || !state["tag"].is_null() || !q.is_empty()}),
    )
}

pub fn controls(state: &Value) -> Reply {
    let mut categories = vec![];
    for (index, category) in std::iter::once("ALL")
        .chain(
            state["categories"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str),
        )
        .enumerate()
    {
        let color = if state["category"] != category {
            "text-white/45 hover:text-white"
        } else if index == 0 {
            "bg-white/10 text-white"
        } else {
            "text-blue-500"
        };
        categories.push(element("button",json!({"type":"button","action":format!("category:{category}"),"className":format!("rounded-full px-4 py-2 text-sm font-semibold transition-colors {color}")}),vec![text(if index==0{"全部"}else{category})]))
    }
    let modes=[("masonry"," 瀑布流"),("film"," 胶片带")].into_iter().map(|(key,title)|{
       let color=if state["view"]==key{"border-white/25 bg-white/5 text-white"}else{"border-transparent text-white/45 hover:text-white"};
       element("button",json!({"type":"button","action":key,"className":format!("flex items-center gap-2 rounded-xl border px-4 py-2 text-sm font-semibold transition-colors {color}")}),vec![slot(key),text(title)])
    }).collect();
    tree(vec![
        block(
            "mt-3 flex items-center justify-center gap-1 border-y border-white/10 py-2 lg:mt-0 lg:border-x lg:border-y-0 lg:px-6 lg:py-0",
            categories,
        ),
        block(
            "mt-2 flex items-center justify-center gap-2 lg:mt-0 lg:justify-end",
            modes,
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filters_keep_stable_indexes_and_group_order() {
        let rows = json!([{"category":"旅行","tags":["Rust"],"stars":8},{"category":"摄影","tags":["RUST"],"stars":8}]);
        let data = json!({"rows":rows,"query":" rust ","category":"ALL","tag":"Rust"});
        let result = gallery(&data).unwrap();
        assert_eq!(result["indices"], json!([0]));
        assert_eq!(result["categories"], json!(["旅行", "摄影"]));
        assert_eq!(
            skills(&json!({"rows":rows,"source":"all","sort":"stars","query":"RuST"})).unwrap(),
            json!([0, 1])
        );
    }
}
