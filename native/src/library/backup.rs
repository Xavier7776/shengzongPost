use super::*;
use unicode_normalization::UnicodeNormalization;
const TABLES: [&str; 12] = [
    "study_notes",
    "study_note_versions",
    "study_note_images",
    "study_note_inbox",
    "study_note_links",
    "study_note_reviews",
    "study_review_log",
    "study_review_settings",
    "study_note_threads",
    "study_note_messages",
    "study_path_progress",
    "study_insights",
];
fn tags(v: &Value) -> bool {
    let mut seen = std::collections::HashSet::new();
    v.as_array().is_some_and(|ts| {
        ts.len() <= 32
            && ts.iter().all(|x| {
                x.as_str().is_some_and(|s| {
                    !s.is_empty()
                        && s.encode_utf16().count() <= 32
                        && !s.contains(['\0', '\r', '\n', ',', '，'])
                        && s.trim() == s
                        && !s.starts_with('#')
                        && s.nfc().eq(s.chars())
                        && seen.insert(s.to_lowercase())
                })
            })
    })
}
fn id(v: &Value) -> bool {
    v.is_string()
        && run("private.read", &json!({"target":"notes","query":{"id":v}}))
            .is_ok_and(|r| r["type"] == "note")
}
fn reference(r: &Value) -> bool {
    id(&r["id"]) && r["title"].is_string() && r["quote"].is_string()
}
async fn validate(v: Value) -> Result<Value> {
    for t in TABLES {
        if !v[t].as_array().is_some_and(|items| {
            items
                .iter()
                .all(|n| n.is_object() && n.get("user_id").is_none())
        }) {
            return Err(invalid());
        }
    }
    for t in ["study_notes", "study_note_versions"] {
        for n in rows(&v[t]) {
            if !(tags(&n["tags"])
                || t == "study_note_versions" && n.get("tags") == Some(&Value::Null))
                || n["revision"]
                    .as_u64()
                    .is_none_or(|r| r == 0 || r >= i32::MAX as u64)
                || run("note.draft", n)? != true
            {
                return Err(invalid());
            }
        }
    }
    for t in ["study_note_images", "study_note_inbox"] {
        for n in rows(&v[t]) {
            let hash = fingerprint(field(n, "image")).await?;
            if !n["fingerprint"].is_null() && n["fingerprint"] != hash {
                return Err(invalid());
            }
            let p = &n["plan"];
            if !p.is_null()
                && (!p["reason"].is_string()
                    || !(p.get("target") == Some(&Value::Null) || id(&p["target"]))
                    || learning::validate_analysis(&p["analysis"]).is_err())
            {
                return Err(invalid());
            }
        }
    }
    for m in rows(&v["study_note_messages"]) {
        if !m["sources"]
            .as_array()
            .is_some_and(|a| a.iter().all(reference))
        {
            return Err(invalid());
        }
    }
    for row in rows(&v["study_insights"]) {
        let c = &row["content"];
        if !c["points"]
            .as_array()
            .is_some_and(|a| a.iter().all(|p| reference(p) && p["point"].is_string()))
            || !c["path"].as_array().is_some_and(|a| {
                a.iter().all(|s| {
                    id(&s["id"])
                        && ["title", "task", "reason"]
                            .iter()
                            .all(|k| s[*k].is_string())
                })
            })
        {
            return Err(invalid());
        }
    }
    let notes = rows(&v["study_notes"]);
    let trash = notes.iter().filter(|n| !n["deleted_at"].is_null()).count();
    Ok(
        json!({"notes":notes.len()-trash,"trash":trash,"images":rows(&v["study_note_images"]).len()+rows(&v["study_note_inbox"]).len(),"versions":rows(&v["study_note_versions"]).len(),"threads":rows(&v["study_note_threads"]).len()}),
    )
}
pub(super) async fn handle(
    c: &Config,
    user: i32,
    peer: SocketAddr,
    op: &str,
    b: &Value,
) -> Result<Value> {
    let db = &c.db;
    let transfer = field(b, "transfer");
    let index = b["index"].as_i64().unwrap_or_default() as i32;
    if matches!(op, "export" | "write" | "replace") {
        let (label, max) = if op == "write" {
            ("note-part", 2048)
        } else {
            ("note-backup", 30)
        };
        likes::attempts(
            db,
            &c.throttle,
            label,
            &user.to_string(),
            &peer.ip().to_string(),
            max,
            max * 2,
            3600,
        )
        .await?;
    }
    match op {
        "export" => {
            sqlx::query("DELETE FROM study_backup_parts WHERE created_at<now()-interval '1 hour'")
                .execute(db)
                .await?;
            return Ok(sqlx::query_scalar("INSERT INTO study_backup_parts(user_id,transfer,part,chunk) VALUES($1,gen_random_uuid(),-1,study_snapshot_json($1)) RETURNING jsonb_build_object('transfer',transfer,'hash',encode(sha256(convert_to(chunk,'UTF8')),'hex'),'parts',ceil(length(chunk)::numeric/400000)::int)").bind(user).fetch_one(db).await?);
        }
        "read" => {
            let chunk:String=sqlx::query_scalar("SELECT substr(chunk,$3,400000) FROM study_backup_parts WHERE user_id=$1 AND transfer=$2::text::uuid AND part=-1 AND created_at>now()-interval '1 hour'").bind(user).bind(transfer).bind(index*400000+1).fetch_optional(db).await?.filter(|s:&String|!s.is_empty()).ok_or_else(conflict)?;
            return Ok(json!({"chunk":chunk}));
        }
        "release" => {
            sqlx::query(
                "DELETE FROM study_backup_parts WHERE user_id=$1 AND transfer=$2::text::uuid",
            )
            .bind(user)
            .bind(transfer)
            .execute(db)
            .await?;
        }
        "write" => {
            sqlx::query("INSERT INTO study_backup_parts(user_id,transfer,part,chunk) VALUES($1,$2::text::uuid,$3,$4) ON CONFLICT(user_id,transfer,part) DO UPDATE SET chunk=excluded.chunk").bind(user).bind(transfer).bind(index).bind(field(b,"chunk")).execute(db).await?;
        }
        "replace" => {
            // Keep one large restore in memory at a time. The database rechecks both hashes under row locks.
            static SLOT: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
            let _permit = SLOT.acquire().await.map_err(|_| conflict())?;
            let count = b["parts"].as_i64().ok_or_else(invalid)? as i32;
            let hash = field(b, "hash");
            let mut raw = String::new();
            for part in 0..count {
                let chunk:String=sqlx::query_scalar("SELECT chunk FROM study_backup_parts WHERE user_id=$1 AND transfer=$2::text::uuid AND part=$3 AND created_at>now()-interval '1 hour'").bind(user).bind(transfer).bind(part).fetch_optional(db).await?.ok_or_else(invalid)?;
                if raw.len() + chunk.len() > 409600000 {
                    return Err(invalid());
                }
                raw.push_str(&chunk)
            }
            let expected = hash.to_owned();
            let parsed = tokio::task::spawn_blocking(move || {
                if format!("{:x}", Sha256::digest(raw.as_bytes())) != expected {
                    return Err(invalid());
                }
                serde_json::from_str::<Value>(&raw).map_err(|_| invalid())
            })
            .await
            .map_err(|_| invalid())??;
            let counts = validate(parsed).await?;
            let ok: bool =
                sqlx::query_scalar("SELECT study_replace_snapshot($1,$2::text::uuid,$3,$4)")
                    .bind(user)
                    .bind(transfer)
                    .bind(hash)
                    .bind(field(b, "previous"))
                    .fetch_one(db)
                    .await
                    .map_err(|_| invalid())?;
            if !ok {
                return Err(conflict());
            }
            return Ok(counts);
        }
        _ => return Err(invalid()),
    }
    Ok(json!({"ok":true}))
}
