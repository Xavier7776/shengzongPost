//! Ranking uses insertion order to break ties. The browser and model cannot
//! supply arbitrary note ids for a generated summary.
use crate::{
    Reply,
    notebook::{text, trim},
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn field<'a>(v: &'a Value, name: &str) -> &'a str {
    v[name].as_str().unwrap_or_default()
}

pub fn diagnose(d: &Value) -> Reply {
    let titles: BTreeMap<_, _> = list(&d["topics"])
        .iter()
        .map(|n| (field(n, "id"), &n["title"]))
        .collect();
    let mut groups: Vec<Vec<&Value>> = vec![];
    let mut by_key = BTreeMap::new();
    for a in list(&d["attempts"]) {
        let id = field(a, "id");
        if !titles.contains_key(id) {
            continue;
        }
        let index = *by_key.entry((id, field(a, "key"))).or_insert_with(|| {
            groups.push(vec![]);
            groups.len() - 1
        });
        groups[index].push(a);
    }
    let mut weak = vec![];
    for group in &mut groups {
        group.sort_by_key(|a| std::cmp::Reverse(a["at"].as_i64().unwrap_or_default()));
        group.truncate(5);
        let first = group[0];
        let last = &first["rating"];
        let struggles = group.iter().filter(|a| a["rating"] != "good").count();
        if last == "good" && (struggles < 2 || group[1]["rating"] == "good") {
            continue;
        }
        let score: f64 = group
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let weight = match field(a, "rating") {
                    "again" => 2.,
                    "hard" => 1.,
                    _ => 0.,
                };
                weight / ((i + 1) as f64)
            })
            .sum();
        let id = field(first, "id");
        weak.push((
            score,
            json!({"id":id,"title":titles[id],"question":first["question"],"last":last,
            "score":score,"struggles":struggles,"total":group.len()}),
        ));
    }
    weak.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(json!({"weak":weak.into_iter().map(|(_,w)|w).collect::<Vec<_>>(),"reviewed":groups.len()}))
}
pub fn recommend(d: &Value) -> Reply {
    let mut problems = BTreeMap::new();
    for w in list(&d["weak"]) {
        problems.entry(field(w, "id")).or_insert(w);
    }
    let mut path = vec![];
    let mut used = BTreeSet::new();
    let mut previous = None;
    let focus = field(d, "focus");
    while path.len() < 6 {
        let mut adjacent = BTreeSet::new();
        if let Some(id) = previous {
            for e in list(&d["edges"]) {
                let (a, b) = (field(e, "a"), field(e, "b"));
                if a == id {
                    adjacent.insert(b);
                } else if b == id {
                    adjacent.insert(a);
                }
            }
        }
        let priority = |n: &Value| {
            let id = field(n, "id");
            let score = problems
                .get(id)
                .and_then(|w| w["score"].as_f64())
                .unwrap_or(0.);
            score * 5.
                + (if adjacent.contains(id) { 3. } else { 0. })
                + (if !focus.is_empty() && n["folder"] == focus {
                    2.
                } else {
                    0.
                })
                + (if n["quizzes"].as_u64().unwrap_or(0) > 0 {
                    0.5
                } else {
                    0.
                })
        };
        let Some(n) = list(&d["notes"])
            .iter()
            .filter(|n| !used.contains(field(n, "id")))
            .min_by(|a, b| priority(b).total_cmp(&priority(a)))
        else {
            break;
        };
        let id = field(n, "id");
        used.insert(id);
        previous = Some(id);
        let reason = if problems.contains_key(id) {
            "优先巩固薄弱题"
        } else if adjacent.contains(id) {
            "与上一步双向关联"
        } else if !focus.is_empty() && n["folder"] == focus {
            "重点目录"
        } else {
            "近期笔记"
        };
        let task = if let Some(w) = problems.get(id) {
            format!("尝试独立作答 · {}", field(w, "question"))
        } else if !field(n, "practice").is_empty() {
            format!("先独立回答 · {}", field(n, "practice"))
        } else {
            String::from("复述主要结论，写下一个具体例子。")
        };
        path.push(json!({"id":id,"title":n["title"],"revision":n["revision"],"done":n["done"],"reason":reason,"task":task}));
    }
    Ok(json!(path))
}
fn indexed<'a>(notes: &'a [Value], item: &Value) -> Option<&'a Value> {
    let pos = usize::try_from(item["index"].as_u64()?)
        .ok()?
        .checked_sub(1)?;
    notes.get(pos)
}
pub fn digest(d: &Value) -> Reply {
    let value = &d["value"];
    let notes = list(&d["notes"]);
    if !value["path"].is_array() {
        return Ok(Value::Null);
    }
    let mut points = vec![];
    let mut unique = BTreeSet::new();
    for p in list(&value["points"]) {
        let (Some(n), Some(quote), Some(point)) = (
            indexed(notes, p),
            text(&p["quote"], 240),
            text(&p["point"], 300),
        ) else {
            continue;
        };
        let quote = trim(quote);
        if trim(point).is_empty()
            || quote.encode_utf16().count() < 2
            || !field(n, "text").contains(quote)
            || !unique.insert(point)
        {
            continue;
        }
        points.push(json!({"id":n["id"],"title":n["title"],"quote":quote,"point":point}));
        if points.len() == 5 {
            break;
        }
    }
    if points.is_empty() {
        return Ok(Value::Null);
    }
    let mut path = vec![];
    let mut used = BTreeSet::new();
    for p in list(&value["path"]) {
        let (Some(n), Some(reason), Some(task)) = (
            indexed(notes, p),
            text(&p["reason"], 100),
            text(&p["task"], 200),
        ) else {
            continue;
        };
        if trim(task).is_empty() || trim(reason).is_empty() || !used.insert(field(n, "id")) {
            continue;
        }
        path.push(json!({"id":n["id"],"title":n["title"],"revision":n["revision"],"done":n["done"],"task":task,"reason":reason}));
        if path.len() == 6 {
            break;
        }
    }
    path.extend(
        list(&d["path"])
            .iter()
            .filter(|n| !used.contains(field(n, "id")))
            .take(6 - path.len())
            .cloned(),
    );
    Ok(json!({"points":points,"path":path}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn equal_priority_keeps_source_order() {
        let data = json!({"notes":[{"id":"a"},{"id":"b"},{"id":"c"}],"edges":[{"a":"c","b":"a"}]});
        let path = recommend(&data).unwrap();
        assert_eq!(path[0]["id"], "a");
        assert_eq!(path[1]["id"], "c");
    }
    #[test]
    fn model_cannot_change_source_or_add_unquoted_text() {
        let mut d = json!({"notes":[{"id":"original","text":"原文摘录"}],"value":{"path":[],"points":[
          {"index":1,"id":"forged","quote":"原文","point":"总结"}]}});
        assert_eq!(digest(&d).unwrap()["points"][0]["id"], "original");
        d["value"]["points"][0]["quote"] = json!("虚构");
        assert_eq!(digest(&d).unwrap(), Value::Null);
    }
}
