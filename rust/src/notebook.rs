//! Formats shared by the browser, the backup importer and the private API.
use serde_json::{Value, json};

pub fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'))
}
pub fn text(v: &Value, limit: usize) -> Option<&str> {
    v.as_str()
        .filter(|s| !s.contains('\0') && s.encode_utf16().count() <= limit)
}
fn image(v: &Value) -> bool {
    let Some((mime, payload)) = v.as_str().and_then(|s| s.split_once(',')) else {
        return false;
    };
    let data = payload.trim_end_matches('=');
    matches!(
        mime,
        "data:image/webp;base64" | "data:image/jpeg;base64" | "data:image/png;base64"
    ) && !data.is_empty()
        && payload.len() - data.len() <= 2
        && data
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/'))
}
pub fn question(v: &Value) -> Option<Value> {
    let q = trim(text(&v["q"], 8000)?);
    let a = trim(text(&v["a"], 32000)?);
    let empty = json!("");
    let c = trim(text(v.get("c").unwrap_or(&empty), 50)?);
    let project = trim(text(v.get("project").unwrap_or(&empty), 80)?);
    let mistakes = v
        .get("mistakes")
        .map_or(Some(0), Value::as_u64)
        .filter(|&n| n <= 2147483647)?;
    let fav = v.get("fav").map_or(Some(false), Value::as_bool)?;
    let archived = v.get("archived").map_or(Some(false), Value::as_bool)?;
    let default = json!({"q":[],"a":[]});
    let images = v.get("images").unwrap_or(&default);
    let front = images["q"].as_array()?;
    let back = images["a"].as_array()?;
    if (q.is_empty() && front.is_empty())
        || (a.is_empty() && back.is_empty())
        || front.len() + back.len() > 8
    {
        return None;
    }
    let mut size = 0;
    for url in front.iter().chain(back) {
        size += url.as_str()?.len();
        if size > 3600000 || !image(url) {
            return None;
        }
    }
    Some(
        json!({"q":q,"a":a,"c":if c.is_empty(){"未分类"}else{c},"project":project,"fav":fav,"archived":archived,"mistakes":mistakes,"images":{"q":front,"a":back}}),
    )
}

// This is a schema allow-list, not a rich HTML parser. Only supported
// Tiptap nodes and marks may enter a saved or restored document.
fn node(v: &Value, depth: u8) -> bool {
    let Some(kind) = v["type"].as_str() else {
        return false;
    };
    if depth > 20
        || if depth == 0 {
            kind != "doc"
        } else {
            !matches!(
                kind,
                "paragraph"
                    | "text"
                    | "heading"
                    | "blockquote"
                    | "bulletList"
                    | "orderedList"
                    | "listItem"
                    | "hardBreak"
                    | "codeBlock"
                    | "horizontalRule"
            )
        }
    {
        return false;
    }
    if kind == "text" && text(&v["text"], 150000).is_none_or(str::is_empty) {
        return false;
    }
    if let Some(attrs) = v.get("attrs")
        && attrs.as_object().is_none_or(|a| {
            a.values()
                .any(|attr| !attr.is_null() && !attr.is_number() && text(attr, 80).is_none())
        })
    {
        return false;
    }
    if let Some(marks) = v.get("marks")
        && marks.as_array().is_none_or(|a| {
            a.iter().any(|m| {
                !matches!(
                    m["type"].as_str(),
                    Some("bold" | "italic" | "code" | "strike" | "underline")
                ) || !matches!(&m["attrs"], Value::Null | Value::Bool(false))
                    && m["attrs"] != 0
                    && m["attrs"] != ""
            })
        })
    {
        return false;
    }
    match v.get("content") {
        None => depth > 0,
        Some(children) => children
            .as_array()
            .is_some_and(|a| a.iter().all(|n| node(n, depth + 1))),
    }
}
pub fn draft(v: &Value) -> bool {
    text(&v["title"], 120).is_some()
        && text(&v["folder"], 60).is_some()
        && node(&v["body"], 0)
        && v["quiz"].as_array().is_some_and(|a| {
            a.len() <= 100
                && a.iter().all(|item| {
                    text(&item["question"], 500).is_some_and(|s| !trim(s).is_empty())
                        && text(&item["answer"], 1600).is_some_and(|s| !trim(s).is_empty())
                })
        })
}

pub fn android(input: &Value) -> Option<Value> {
    let row = &input["row"];
    let unit = row["unitId"].as_str()?;
    let mut pieces = unit.split('-');
    let kind = pieces.next()?;
    let n = pieces.next().unwrap_or_default();
    let stage = pieces.next().unwrap_or_default();
    let track = match kind {
        "lc" => "algorithm",
        "hw" => "hardware",
        "project" if matches!(n, "8" | "9") => "ai",
        "project" => "project",
        "java"
            if matches!(
                n,
                "23" | "27" | "28" | "29" | "30" | "31" | "32" | "33" | "34" | "35"
            ) =>
        {
            "ai"
        }
        "java" => "backend",
        _ => "other",
    };
    let outcome = match row["outcome"].as_str()? {
        "INDEPENDENT" => "independent",
        "HINTED" => "hinted",
        "AGAIN" => "again",
        _ => return None,
    };
    let suffix = match (kind, stage) {
        ("java", "read") => " · 理解",
        ("java", "lab") => " · 验证",
        ("java", "recall") => " · 复述",
        _ => "",
    };
    let title = match input["name"].as_str() {
        Some(name) => format!("{name}{suffix}"),
        None => unit.into(),
    };
    crate::study::entry(
        &json!({
            "id":format!("android:{}",row["id"].as_str()?),"recordedAt":row["timestamp"],"title":title,"track":track,
            "date":row["date"],"minutes":row["minutes"],"outcome":outcome,"note":row["note"],"review":row["review"]
        }),
        true,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_legacy_question_and_limits_images() {
        let mut old = json!({"q":" Q ","a":"A"});
        assert_eq!(question(&old).unwrap()["c"], "未分类");
        old["images"] = json!({"q":["data:image/png;base64,QQ=="],"a":[]});
        assert!(question(&old).is_some());
        old["images"]["q"][0] = json!("data:image/svg+xml;base64,QQ==");
        assert!(question(&old).is_none());
    }
    #[test]
    fn rejects_unsupported_marks_and_deep_trees() {
        let mut n = json!({"type":"text","text":"hello","marks":[{"type":"bold"}]});
        assert!(node(&n, 1));
        n["marks"][0]["type"] = json!("link");
        assert!(!node(&n, 1));
        n = json!({"type":"paragraph"});
        for _ in 0..20 {
            n = json!({"type":"blockquote","content":[n]})
        }
        assert!(!node(&n, 1));
    }
}
