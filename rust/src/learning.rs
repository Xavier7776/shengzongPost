//! Private learning operations. The host does I/O and runs the editor's
//! format-specific checks. Never pass provider credentials or image bytes.
use crate::{
    Reply, calendar,
    desk::uuid,
    notebook::{text, trim},
    study,
};
use serde_json::{Value, json};

fn id(v: &Value) -> bool {
    v.as_str().is_some_and(uuid)
}
fn safe(v: &Value) -> bool {
    v.as_i64()
        .is_some_and(|n| n.unsigned_abs() <= 9007199254740991)
}
fn optional(v: Option<&Value>) -> bool {
    v.is_some_and(|x| x.is_null() || id(x))
}
fn present(v: &Value, max: usize) -> bool {
    text(v, max).is_some_and(|s| !trim(s).is_empty())
}

fn inbox(b: &Value) -> bool {
    match b["type"].as_str() {
        Some("restoreImages") => id(&b["target"]) && safe(&b["revision"]),
        Some("restore") => id(&b["target"]) && safe(&b["revision"]) && safe(&b["version"]),
        Some("stage" | "discard") => id(&b["imageId"]),
        Some("apply" | "keep") => id(&b["imageId"]) && optional(b.get("target")),
        _ => false,
    }
}
fn learn(b: &Value) -> bool {
    let note = &b["id"];
    if !optional(b.get("id")) {
        return false;
    }
    match b["type"].as_str() {
        Some("settings") => true,
        Some("removeThread") => id(note) && safe(&b["turns"]),
        Some("link") => {
            id(note) && id(&b["other"]) && b["other"] != *note && b["enabled"].is_boolean()
        }
        Some("grade") => {
            id(note)
                && safe(&b["attempts"])
                && b["attempts"].is_u64()
                && b["key"].as_str().is_some_and(|v| {
                    v.len() == 64
                        && v.bytes()
                            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
                })
                && matches!(b["grade"].as_str(), Some("again" | "hard" | "good"))
        }
        Some("ask") => {
            present(&b["question"], 600)
                && (b["thread"].is_null() || id(&b["thread"]) && safe(&b["turns"]))
                && (b["range"] == "all"
                    || id(note) && matches!(b["range"].as_str(), Some("one" | "linked")))
        }
        Some("suggest" | "quiz") => id(note),
        _ => false,
    }
}

pub fn command(d: &Value) -> Reply {
    let b = &d["body"];
    if !d["owner"].as_i64().is_some_and(|n| n != 0) || b["owner"] != d["owner"] {
        return Ok(json!("denied"));
    }
    let ok = match d["target"].as_str() {
        Some("inbox") => inbox(b),
        Some("learning") => learn(b),
        Some("insights") => match b["type"].as_str() {
            Some("step") => id(&b["id"]) && safe(&b["revision"]) && b["done"].is_boolean(),
            Some("read" | "generate" | "refresh") => true,
            _ => false,
        },
        Some("analyze") => {
            let staged = b["inbox"] == true;
            let valid = id(&b["imageId"])
                && if staged {
                    optional(b.get("id")) && optional(b.get("last"))
                } else {
                    id(&b["id"]) && text(&b["context"], 3000).is_some()
                };
            return Ok(json!(if !valid {
                "invalid"
            } else if staged {
                "staged"
            } else {
                "saved"
            }));
        }
        Some("format") => {
            let max = d["limit"].as_u64().unwrap_or(0) as usize;
            return Ok(json!(if present(&b["text"], max) {
                "format"
            } else {
                "invalid"
            }));
        }
        _ => false,
    };
    Ok(if ok {
        b["type"].clone()
    } else {
        json!("invalid")
    })
}

pub fn question(d: &Value) -> Reply {
    let raw = &d["data"];
    let valid = |key: &str, n| {
        text(&raw[key], n)
            .filter(|s| !s.to_ascii_lowercase().contains("data:image/"))
            .map(trim)
    };
    let (Some(q), Some(a)) = (valid("q", 8000), valid("a", 32000)) else {
        return Ok(Value::Null);
    };
    if (q.is_empty() && a.is_empty())
        || (d["needQ"] == true && q.is_empty())
        || (d["needA"] == true && a.is_empty())
    {
        return Ok(Value::Null);
    }
    Ok(json!({"q":q,"a":a}))
}
pub fn proposal(b: &Value) -> Reply {
    let Some(plan) = study::plan(&b["snapshot"]) else {
        return Ok(Value::Null);
    };
    if !b["date"].as_str().is_some_and(calendar::date) || !present(&b["instruction"], 800) {
        return Ok(Value::Null);
    }
    Ok(
        json!({"date":b["date"],"plan":plan,"instruction":trim(b["instruction"].as_str().unwrap_or_default())}),
    )
}

pub fn edition(d: &Value) -> Reply {
    let old = d["previous"].as_str().is_some_and(|s| {
        s.len() == 64
            && s.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    });
    let revise = d["action"] == "revise";
    if d["action"] == "failure" {
        return Ok(json!(
            match (revise || d["revision"] == true, d["category"].as_str()) {
                (_, Some("conflict")) => 409,
                (true, Some("source_unverified")) => 422,
                (false, Some("source_unverified")) => 502,
                (true, _) => 503,
                (false, _) => 500,
            }
        ));
    }
    if revise {
        return Ok(json!(if d["contract"] != true
            || d["valid"] != true
            || d["version"] != 2
            || d["slug"] != d["expected"]
            || !old
        {
            400
        } else {
            200
        }));
    }
    Ok(json!(if d["valid"] != true {
        422
    } else if d["date"] != d["today"] {
        409
    } else {
        200
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_a_note_for_scoped_questions() {
        let mut b = json!({"type":"ask","range":"one","question":"hello","id":null});
        assert!(!learn(&b));
        b["range"] = json!("all");
        assert!(learn(&b));
        b["thread"] = json!("broken");
        assert!(!learn(&b));
    }
    #[test]
    fn formatting_cannot_drop_the_answer() {
        assert!(
            question(&json!({"data":{"q":"one","a":""},"needA":true}))
                .unwrap()
                .is_null()
        );
        assert!(
            question(&json!({"data":{"q":"data:image/png","a":"one"}}))
                .unwrap()
                .is_null()
        );
    }
}
