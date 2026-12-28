//! Single-use mobile pairing. No plaintext credentials in storage.
use super::*;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use sha2::{Digest, Sha256};
fn digest(key: &str) -> String {
    format!("{:x}", Sha256::digest(key.as_bytes()))
}
pub async fn current(db: &PgPool, id: i32) -> Result<Value> {
    Ok(sqlx::query_scalar("SELECT jsonb_build_object('name',device_name,'lastSyncAt',to_char(last_sync_at AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"')) FROM study_sync_devices WHERE user_id=$1 AND device_token_hash IS NOT NULL")
        .bind(id).fetch_optional(db).await?.unwrap_or_default())
}
pub async fn pair(db: &PgPool, id: i32) -> Result<Value> {
    let code = B64.encode(session::random::<18>()?);
    sqlx::query("INSERT INTO study_sync_devices(user_id,pairing_hash,pairing_expires_at) VALUES($1,$2,now()+interval '10 minutes')
        ON CONFLICT(user_id) DO UPDATE SET pairing_hash=excluded.pairing_hash,pairing_expires_at=excluded.pairing_expires_at")
        .bind(id).bind(digest(&code)).execute(db).await?;
    Ok(code.into())
}
fn bad() -> Failure {
    Failure(StatusCode::BAD_REQUEST, "学习记录格式无效。")
}
fn android(r: &Value) -> Result<Value> {
    let id = r["unitId"].as_str().ok_or_else(bad)?;
    let base = if id.starts_with("java-") {
        id.split('-').take(2).collect::<Vec<_>>().join("-")
    } else {
        id.to_owned()
    };
    let name = rows(&study::COURSE["catalog"])
        .iter()
        .find(|u| u["id"] == base || u["id"] == format!("{base}-read"))
        .map(|u| field(u, "title").trim_end_matches(" · 理解"));
    let entry = run("study.android", &json!({"row":r,"name":name}))?;
    if entry.is_null() {
        return Err(bad());
    }
    Ok(entry)
}
pub async fn sync(Extension(auth): Extension<Auth>, h: HeaderMap, raw: Body) -> Result<Response> {
    let c = auth.config()?;
    if h.contains_key(header::COOKIE)
        || h.contains_key(header::ORIGIN)
        || h.contains_key(header::REFERER)
        || h.contains_key("sec-fetch-site")
    {
        c.guard(&h)?
    }
    let data = body(raw, 4 * 1024 * 1024).await?;
    let command = run(
        "private.device",
        &json!({"action":data["action"],"name":data["name"],"code":data["code"],"count":data["records"].as_array().map(Vec::len)}),
    )?;
    let ok = |v: Value| reply(json!({"status":200,"body":v}));
    let db = &c.db;
    let action = field(&command, "type");
    if action == "badPair" {
        return Err(Failure(StatusCode::BAD_REQUEST, "配对信息不正确。"));
    }
    if action == "pair" {
        let token = B64.encode(session::random::<32>()?);
        let result=sqlx::query("UPDATE study_sync_devices d SET device_token_hash=$1,device_name=$2,linked_at=now(),last_sync_at=NULL,pairing_hash=NULL,pairing_expires_at=NULL
            FROM users u WHERE d.user_id=u.id AND u.role='admin' AND d.pairing_hash=$3 AND d.pairing_expires_at>now()")
            .bind(digest(&token)).bind(field(&command,"name")).bind(digest(field(&data,"code"))).execute(db).await?;
        if result.rows_affected() != 1 {
            return Err(Failure(StatusCode::UNAUTHORIZED, "配对码已过期或已使用。"));
        }
        return ok(json!({"token":token}));
    }
    let unauthorized = || Failure(StatusCode::UNAUTHORIZED, "请重新配对手机。");
    let token = h
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .filter(|v| {
            v.len() == 43
                && v.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        })
        .ok_or_else(unauthorized)?;
    let mut tx = db.begin().await?;
    let id:i32=sqlx::query_scalar("SELECT d.user_id FROM study_sync_devices d JOIN users u ON u.id=d.user_id WHERE d.device_token_hash=$1 AND u.role='admin' FOR UPDATE OF d")
        .bind(digest(token)).fetch_optional(&mut *tx).await?.ok_or_else(unauthorized)?;
    let result = match action {
        "disconnect" => {
            sqlx::query("UPDATE study_sync_devices SET device_token_hash=NULL,device_name=NULL,linked_at=NULL,last_sync_at=NULL WHERE user_id=$1").bind(id).execute(&mut *tx).await?;
            json!({"disconnected":true})
        }
        "records" => {
            let batch = rows(&data["records"])
                .iter()
                .map(android)
                .collect::<Result<Vec<Value>>>()?;
            let inserted = insert(&mut *tx, id, &Value::Array(batch), false).await?;
            sqlx::query("UPDATE study_sync_devices SET last_sync_at=now() WHERE user_id=$1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            json!({"received":rows(&data["records"]).len(),"inserted":rows(&inserted).len()})
        }
        _ => return Err(bad()),
    };
    tx.commit().await?;
    ok(result)
}
