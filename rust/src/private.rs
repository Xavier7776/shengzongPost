//! Request decisions for private study data. Binary attachments, credentials
//! and database connections stay in the host.
use crate::{
    Reply,
    desk::uuid,
    notebook::{draft, question, text, trim},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn id(v: &Value) -> bool {
    v.as_str().is_some_and(uuid)
}
fn safe_rev(v: &Value) -> Option<u64> {
    v.as_u64().filter(|&n| n < 2147483647)
}
fn op(kind: &str) -> Value {
    json!({"type":kind})
}
fn invalid() -> Value {
    op("invalid")
}

fn questions(b: &Value) -> Option<Value> {
    let kind = b["type"].as_str()?;
    let rev = safe_rev(&b["revision"])?;
    if !id(&b["id"]) || rev == 0 && kind != "save" {
        return None;
    }
    match kind {
        "save" => {
            let item = question(&b["item"])?;
            if let Some(link) = b.get("noteId")
                && (rev != 0 || !id(link) || item["project"] == "实验结果对比")
            {
                return None;
            }
            Some(json!({"type":"save","draft":item}))
        }
        "mark" if b["fav"].is_boolean() && b["archived"].is_boolean() => Some(op(kind)),
        "mistake" | "mastered" | "delete" => Some(op(kind)),
        _ => None,
    }
}

fn notes(b: &Value, length: &Value) -> Option<Value> {
    if !id(&b["id"]) {
        return None;
    }
    let kind = b["type"].as_str()?;
    match kind {
        "attach" if id(&b["imageId"]) => Some(op(kind)),
        "detach" if id(&b["imageId"]) && b["revision"].as_u64()? > 0 => Some(op(kind)),
        "delete" if safe_rev(&b["revision"])? > 0 => Some(op(kind)),
        "save"
            if safe_rev(&b["revision"]).is_some()
                && length.as_u64()? <= 600000
                && draft(&b["draft"]) =>
        {
            Some(op(kind))
        }
        _ => None,
    }
}

fn library(b: &Value) -> Option<Value> {
    let kind = b["type"].as_str()?;
    match kind {
        "search" if text(&b["query"], 160).is_some() => Some(op(kind)),
        "import" => {
            let files = b["files"].as_array()?;
            if !(1..=50).contains(&files.len()) {
                return None;
            }
            for file in files {
                let name = text(&file["name"], 255)?.to_ascii_lowercase();
                if !name.ends_with(".md") && !name.ends_with(".markdown") {
                    return None;
                }
                text(&file["text"], 300000)?;
            }
            Some(op(kind))
        }
        "previews" | "export" | "delete" | "edit" => {
            let rows = b["rows"].as_array()?;
            if !(1..=1000).contains(&rows.len()) || kind == "previews" && rows.len() > 24 {
                return None;
            }
            let mut seen = BTreeSet::new();
            for r in rows {
                if !id(&r["id"])
                    || !seen.insert(r["id"].as_str()?.to_ascii_lowercase())
                    || safe_rev(&r["revision"])? == 0
                {
                    return None;
                }
                if let Some(folder) = r.get("folder") {
                    text(folder, 60)?;
                }
                if kind == "edit" && r.get("tags").is_none() && r.get("folder").is_none() {
                    return None;
                }
            }
            Some(op(kind))
        }
        _ => None,
    }
}

fn recovery(b: &Value) -> Option<Value> {
    let kind = b["type"].as_str()?;
    match kind {
        "trash" | "export" => return Some(op(kind)),
        "restore" | "purge" => {
            let valid = b["items"].as_array().is_some_and(|items| {
                !items.is_empty()
                    && items.iter().all(|i| {
                        id(&i["id"]) && i["revision"].as_i64().is_some() && i["deleted"].is_string()
                    })
            });
            return Some(op(if valid { kind } else { "stale" }));
        }
        _ => {}
    }
    if !id(&b["transfer"]) {
        return None;
    }
    let digest = |v: &Value| {
        v.as_str().is_some_and(|s| {
            s.len() == 64
                && s.bytes()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        })
    };
    match kind {
        "release" => Some(op(kind)),
        "read" if b["index"].as_u64()? < 1024 => Some(op(kind)),
        "write"
            if b["index"].as_u64()? < 1024
                && (1..=400000).contains(&b["chunk"].as_str()?.encode_utf16().count()) =>
        {
            Some(op(kind))
        }
        "replace"
            if digest(&b["hash"])
                && digest(&b["previous"])
                && (1..=1024).contains(&b["parts"].as_u64()?) =>
        {
            Some(op(kind))
        }
        _ => None,
    }
}

pub fn request(d: &Value) -> Reply {
    let b = &d["body"];
    let Some(owner) = d["owner"].as_i64().filter(|&n| n != 0) else {
        return Ok(op("denied"));
    };
    let target = d["target"].as_str().unwrap_or_default();
    if target == "questions" && !b.is_object() {
        return Ok(invalid());
    }
    if b["owner"] != owner || (target == "questions" && owner < 0) {
        return Ok(op("denied"));
    }
    let result = match target {
        "questions" => questions(b),
        "notes" => notes(b, &d["length"]),
        "library" => library(b),
        "recovery" => recovery(b),
        _ => None,
    };
    Ok(result.unwrap_or_else(invalid))
}

pub fn read(d: &Value) -> Reply {
    let q = &d["query"];
    if !id(&q["id"]) {
        return Ok(invalid());
    }
    if d["target"] == "notes" {
        return Ok(match q.get("imageId") {
            None => op("note"),
            Some(k) if id(k) => op("image"),
            _ => invalid(),
        });
    }
    let Some(revision) = safe_rev(&q["revision"]).filter(|&v| v > 0) else {
        return Ok(invalid());
    };
    if q.get("side").is_none() {
        return Ok(json!({"type":"images","revision":revision}));
    }
    if matches!(q["side"].as_str(), Some("q" | "a")) && q["index"].as_u64().is_some_and(|v| v < 8) {
        return Ok(json!({"type":"image","revision":revision,"side":q["side"],"index":q["index"]}));
    }
    Ok(invalid())
}

pub fn device(d: &Value) -> Reply {
    if d["action"] == "pair" {
        let name = d["name"].as_str().map(trim).unwrap_or_default();
        let code = d["code"].as_str().unwrap_or_default();
        return Ok(
            if (1..=80).contains(&name.encode_utf16().count())
                && !name.contains('\0')
                && code.len() == 24
                && code
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            {
                json!({"type":"pair","name":name})
            } else {
                op("badPair")
            },
        );
    }
    if d["action"] == "disconnect" {
        return Ok(op("disconnect"));
    }
    Ok(
        if d["action"] == "records" && d["count"].as_u64().is_some_and(|n| n <= 200) {
            op("records")
        } else {
            invalid()
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn negative_space_is_not_an_admin() {
        let mut data = json!({"target":"library","owner":-12,"body":{"type":"search","owner":-12,"query":"学习"}});
        assert_eq!(request(&data).unwrap(), op("search"));
        data["target"] = json!("questions");
        assert_eq!(request(&data).unwrap(), op("denied"));
        data["owner"] = json!(12);
        assert_eq!(request(&data).unwrap(), op("denied"));
    }
    #[test]
    fn duplicate_ids_and_malformed_backups() {
        let id = "abbaabba-1234-4567-8912-abbaabbaabba";
        let mut b = json!({"type":"delete","rows":[{"id":id,"revision":1},{"id":id.to_uppercase(),"revision":1}]});
        assert!(library(&b).is_none());
        b = json!({"type":"read","transfer":id,"index":1024});
        assert!(recovery(&b).is_none());
        b["index"] = json!(1023);
        assert_eq!(recovery(&b), Some(op("read")));
    }
}
