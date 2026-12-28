use super::{Node, block, element, slot, text, tree};
use crate::Reply;
use serde_json::{Value, json};

// Dashboard tags are exact matches, unlike the public search. Keep the
// browser's UTF-16 ordering even for non-BMP tags.
pub fn admin(s: &Value) -> Reply {
    let mut tags = vec![];
    let mut indices = vec![];
    let tag = s["tag"].as_str().filter(|t| !t.is_empty());
    for (i, p) in s["posts"]
        .as_array()
        .ok_or("文章列表无效")?
        .iter()
        .enumerate()
    {
        let mut matches = tag.is_none();
        for t in p["tags"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            matches |= Some(t) == tag;
            tags.push(t);
        }
        let status = match s["status"].as_str() {
            Some("published") => p["published"] == true,
            Some("draft") => p["published"] != true,
            _ => true,
        };
        if matches && status {
            indices.push(i);
        }
    }
    tags.sort_unstable_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    tags.dedup();
    Ok(json!({"indices":indices,"tags":tags}))
}

#[cfg(test)]
#[test]
fn drafts_keep_the_full_filter_list() {
    let result = admin(&json!({"tag":"Rust","status":"draft","posts":[
        {"tags":["Rust","Rust"],"published":false},{"tags":["rust","JS"],"published":false},
        {"tags":["Rust"],"published":true}]}))
    .unwrap();
    assert_eq!(result, json!({"indices":[0],"tags":["JS","Rust","rust"]}));
}

pub fn select(state: &Value) -> Reply {
    let q = state["query"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let tag = state["tag"]
        .as_str()
        .filter(|v| !v.is_empty())
        .map(str::to_lowercase);
    let posts = state["posts"].as_array().ok_or("文章列表无效")?;
    let mut matched: Vec<usize> = posts
        .iter()
        .enumerate()
        .filter_map(|(idx, p)| {
            let tags = || {
                p["tags"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
            };
            if let Some(needle) = &tag
                && !tags().any(|s| s.to_lowercase() == *needle)
            {
                return None;
            }
            let includes = |s: &str| s.to_lowercase().contains(&q);
            (q.is_empty()
                || ["title", "excerpt"]
                    .iter()
                    .any(|&k| includes(p[k].as_str().unwrap_or_default()))
                || tags().any(includes))
            .then_some(idx)
        })
        .collect();
    if state["sort"] == "oldest" {
        matched.reverse()
    }
    let filtering = !q.is_empty() || !state["tag"].is_null();
    let mixed = !filtering && state["page"] == 1;
    let latest = if mixed { matched.len().min(3) } else { 0 };
    let mut popular = Vec::new();
    if mixed {
        for (i, slug) in state["popular"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            if !matched[..latest].iter().any(|&j| posts[j]["slug"] == *slug) {
                popular.push(i)
            }
            if popular.len() == 5 {
                break;
            }
        }
    }
    Ok(
        json!({"matched":matched,"latest":latest,"popular":popular,"mixed":mixed,"filtering":filtering}),
    )
}

pub fn pagination(input: &Value) -> Reply {
    let current = input["page"].as_u64().unwrap_or(1);
    let total = input["total"].as_u64().unwrap_or(1);
    let arrow = |icon: &str, target: u64, disabled: bool| {
        element(
            "button",
            json!({
        "className":"p-2 rounded-xl border border-gray-200 text-gray-500 hover:border-blue-400 hover:text-blue-600 disabled:opacity-30 disabled:cursor-not-allowed transition-colors",
        "disabled":disabled,"action":target.to_string(),"key":icon}),
            vec![slot(icon)],
        )
    };
    let mut pages = vec![arrow("prev", current.saturating_sub(1), current <= 1)];
    let page = |n: u64| -> Node {
        let css = if n == current {
            "bg-blue-600 text-white"
        } else {
            "border border-gray-200 text-gray-600 hover:border-blue-400 hover:text-blue-600"
        };
        element(
            "button",
            json!({"className":format!("w-9 h-9 rounded-xl text-sm font-bold transition-colors {css}"),"action":n.to_string()}),
            vec![text(&n.to_string())],
        )
    };
    let dots = || {
        element(
            "span",
            json!({"className":"px-2 text-gray-300"}),
            vec![text("…")],
        )
    };
    if total <= 7 {
        pages.extend((1..=total).map(page))
    } else {
        pages.push(page(1));
        if current > 3 {
            pages.push(dots())
        }
        pages.extend(
            (current.saturating_sub(1).max(2)..=current.saturating_add(1).min(total - 1)).map(page),
        );
        if current < total - 2 {
            pages.push(dots())
        }
        pages.push(page(total))
    }
    pages.push(arrow("next", current.saturating_add(1), current >= total));
    tree(vec![block(
        "flex items-center justify-center gap-2 mt-16",
        pages,
    )])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mixed_sections_keep_posts_and_deduplicate_popular() {
        let mut data = json!({"posts":[{"slug":"a","title":"Rust","tags":["后端"]},{"slug":"b","title":"移动端"}],
            "page":1,"popular":["b","c","a"]});
        assert_eq!(select(&data).unwrap()["popular"], json!([1]));
        data["query"] = "RUST".into();
        assert_eq!(select(&data).unwrap()["matched"], json!([0]));
        assert_eq!(select(&data).unwrap()["mixed"], false);
    }
}

pub fn shortcut(s: &Value) -> Reply {
    if s["editing"] == true || matches!(s["tag"].as_str(), Some("INPUT" | "TEXTAREA" | "SELECT")) {
        return Ok(Value::Null);
    }
    let target = match s["key"].as_str() {
        Some("t" | "T" | "Home") => return Ok(json!("top")),
        Some("ArrowLeft") => &s["prevSlug"],
        Some("ArrowRight") => &s["nextSlug"],
        _ => return Ok(Value::Null),
    };
    Ok(target
        .as_str()
        .filter(|v| !v.is_empty())
        .map_or(Value::Null, |slug| json!(format!("/blog/{slug}"))))
}

#[test]
fn shortcuts_respect_editor_and_article_edges() {
    let mut s = json!({"key":"ArrowLeft","tag":"INPUT","prevSlug":"a"});
    assert_eq!(shortcut(&s).unwrap(), Value::Null);
    s["tag"] = json!("DIV");
    assert_eq!(shortcut(&s).unwrap(), "/blog/a");
    s["key"] = json!("ArrowRight");
    assert_eq!(shortcut(&s).unwrap(), Value::Null);
    s["key"] = json!("Home");
    assert_eq!(shortcut(&s).unwrap(), "top");
    s["editing"] = json!(true);
    assert_eq!(shortcut(&s).unwrap(), Value::Null);
}
