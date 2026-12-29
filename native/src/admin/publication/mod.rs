use super::*;
use chrono::Utc;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
pub(crate) mod audit;
mod quality;
mod text;
use quality::validate;
use text::body;
fn topic(e: &Value) -> Option<&'static str> {
    Some(match field(e, "topic") {
        "agent" => "Agent 前沿",
        "rag" => "RAG 与检索",
        "engineering" => "软件工程",
        "multimodal" => "多模态技术",
        _ => return None,
    })
}
pub(crate) fn preflight(e: &Value, today: &str) -> Value {
    let (mut errors, count) = quality::inspect(e);
    if e["date"] != today {
        errors.push(format!(
            "edition date must be today in Asia/Shanghai ({today})"
        ))
    }
    if !errors.is_empty() {
        return json!({"ok":false,"errors":errors,"charCount":count});
    }
    json!({"ok":true,"scope":"offline_validation_only","date":today,"version":e["version"],"slug":slug(e),"fingerprint":fingerprint(e),"charCount":count,"canonicalBytes":e.to_string().len(),"textBytes":body(e).len()})
}
#[test]
fn offline_publication_errors() {
    let mut e = example();
    assert_eq!(preflight(&e, field(&e, "date"))["ok"], true);
    let mut expected = Vec::new();
    for (i, b) in e["blocks"].as_array_mut().unwrap().iter_mut().enumerate() {
        if b["type"] == "quiz" {
            b["question"] = json!("问".repeat(19));
            expected.push(format!("block {i}: quiz"));
        }
    }
    assert!(expected.len() >= 2);
    assert_eq!(preflight(&e, field(&e, "date"))["errors"], json!(expected));
}
fn fingerprint(e: &Value) -> String {
    format!("{:x}", Sha256::digest(e.to_string()))
}
fn slug(e: &Value) -> String {
    format!("daily-learn-{}", field(e, "date"))
}
pub(crate) async fn article(db: &PgPool, key: &str) -> Result<Option<maud::Markup>> {
    let row=sqlx::query_scalar::<_,Value>("SELECT jsonb_build_object('doc',l.document,'body',p.content,'title',p.title,'date',l.edition_date,'topic',l.topic) FROM learn_editions l JOIN posts p ON l.post_id=p.id WHERE p.published AND p.slug=$1 AND l.status='published'").bind(key).fetch_optional(db).await?;
    Ok(row.and_then(|r| {
        let v = &r["doc"];
        ((validate(v).is_some() || audit::historical(v))
            && slug(v) == key
            && r["body"] == body(v)
            && r["title"] == v["title"]
            && r["topic"] == v["topic"]
            && r["date"] == v["date"])
            .then(|| text::reader(v, key))
    }))
}
pub(super) async fn read(
    Extension(auth): Extension<Auth>,
    Param(key): Param<String>,
    h: HeaderMap,
) -> Result<Json<Value>> {
    let c = gate(&auth, &h, false).await?;
    let e: Value = sqlx::query_scalar(
        "SELECT l.document FROM learn_editions l JOIN posts p ON p.id=l.post_id WHERE p.slug=$1",
    )
    .bind(key)
    .fetch_optional(&c.db)
    .await?
    .ok_or_else(missing)?;
    validate(&e).ok_or_else(conflict)?;
    Ok(Json(json!({"edition":e,"fingerprint":fingerprint(&e)})))
}
pub(super) async fn revise(
    Extension(auth): Extension<Auth>,
    Param(key): Param<String>,
    h: HeaderMap,
    raw: Body,
) -> Result<Json<Value>> {
    let c = gate(&auth, &h, true).await?;
    let data = workspace::body(raw, 220000).await?;
    let e = &data["edition"];
    if run(
        "learning.edition",
        &json!({"action":"revise","contract":true,"valid":validate(e).is_some(),"version":e["version"],"slug":key,"expected":slug(e),"previous":data["previousFingerprint"]}),
    )? != 200
    {
        return Err(bad());
    }
    let mut v = write(&c.db, e, data["previousFingerprint"].as_str()).await?;
    visibility(c, &mut v).await;
    Ok(Json(v))
}
async fn visibility(c: &session::Config, v: &mut Value) {
    let Ok(client) = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(3))
        .build()
    else {
        return;
    };
    let key = field(v, "slug");
    let url = format!("{}/blog/{key}", c.origin);
    let fingerprint = format!("data-learn-fingerprint=\"{}\"", field(v, "fingerprint"));
    for attempt in 0..3 {
        if attempt != 0 {
            tokio::time::sleep(Duration::from_millis(250)).await
        }
        let Ok(mut r) = client
            .get(&url)
            .header("cache-control", "no-cache")
            .send()
            .await
        else {
            continue;
        };
        if !r.status().is_success() {
            continue;
        }
        let mut bytes = vec![];
        while let Ok(Some(chunk)) = r.chunk().await {
            if bytes.len() + chunk.len() > 2000000 {
                break;
            }
            bytes.extend_from_slice(&chunk)
        }
        let body = String::from_utf8_lossy(&bytes);
        if body.contains(&fingerprint) && body.contains(&format!("data-learn-slug=\"{key}\"")) {
            v["publicStatus"] = json!("public_ready");
            break;
        }
    }
}
fn verify(secret: &str, ts: &str, hex: &str, bytes: &[u8], now: i64) -> Result<()> {
    if secret.encode_utf16().count() < 32 {
        return Err(Failure(StatusCode::SERVICE_UNAVAILABLE, "unconfigured"));
    }
    if ts.len() != 10
        || !ts.bytes().all(|c| c.is_ascii_digit())
        || ts.parse::<i64>().map_or(true, |t| t.abs_diff(now) > 120)
        || hex.len() != 64
        || !hex.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Err(session::denied());
    }
    let mut tag = [0; 32];
    for (i, b) in tag.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).map_err(|_| session::denied())?
    }
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).map_err(|_| bad())?;
    mac.update(ts.as_bytes());
    mac.update(b".");
    mac.update(bytes);
    mac.verify_slice(&tag).map_err(|_| session::denied())
}
pub(super) async fn publish(
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    raw: Body,
) -> Result<Response> {
    let secret = std::env::var("LEARN_PUBLISH_SECRET").unwrap_or_default();
    let get = |k: &str| h.get(k).and_then(|v| v.to_str().ok()).unwrap_or("");
    let bytes = axum::body::to_bytes(raw, 180000)
        .await
        .map_err(|_| Failure(StatusCode::PAYLOAD_TOO_LARGE, "too large"))?;
    let now = Utc::now();
    verify(
        &secret,
        get("x-learn-timestamp"),
        get("x-learn-signature"),
        &bytes,
        now.timestamp(),
    )?;
    let e: Value = serde_json::from_slice(&bytes).map_err(|_| bad())?;
    let today = (now + chrono::Duration::hours(8)).date_naive().to_string();
    let code = run(
        "learning.edition",
        &json!({"action":"publish","valid":validate(&e).is_some(),"date":e["date"],"today":today}),
    )?;
    if code == 422 {
        return Err(Failure(
            StatusCode::UNPROCESSABLE_ENTITY,
            "quality check failed",
        ));
    }
    if code != 200 {
        return Err(Failure(StatusCode::CONFLICT, "wrong Shanghai date"));
    }
    let c = auth.config()?;
    let mut v = write(&c.db, &e, None).await?;
    visibility(c, &mut v).await;
    Ok((
        if v["created"] == true {
            StatusCode::CREATED
        } else {
            StatusCode::OK
        },
        Json(v),
    )
        .into_response())
}
#[cfg(not(test))]
async fn sources(e: &Value, revision: bool) -> Result<()> {
    let failed = || {
        Failure(
            if revision {
                StatusCode::UNPROCESSABLE_ENTITY
            } else {
                StatusCode::BAD_GATEWAY
            },
            "source_unverified",
        )
    };
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(4))
        .user_agent("MindStack-Learn/1.0")
        .build()
        .map_err(|_| failed())?;
    let mut urls: std::collections::BTreeSet<_> = rows(&e["sources"])
        .iter()
        .map(|s| field(s, "url"))
        .collect();
    // Only reproduction links covered by the V2 validator are eligible for network access.
    if e["version"] == 2 {
        for item in std::iter::once(&e["evidence"])
            .chain(rows(&e["otherUpdates"]))
            .chain(
                rows(&e["blocks"])
                    .iter()
                    .filter(|b| !matches!(field(b, "type"), "heading" | "code")),
            )
        {
            if item["evidenceType"] == "site_reproduction" {
                urls.insert(field(&item["reproduction"], "artifactUrl"));
            }
        }
    }
    let mut checks = tokio::task::JoinSet::new();
    for url in urls {
        let req = client.get(url);
        checks.spawn(async move { req.send().await.is_ok_and(|r| r.status().is_success()) });
    }
    while let Some(check) = checks.join_next().await {
        if !matches!(check, Ok(true)) {
            return Err(failed());
        }
    }
    Ok(())
}
#[cfg(test)]
async fn sources(_: &Value, _: bool) -> Result<()> {
    Ok(())
}
async fn current(db: &PgPool, e: &Value) -> Result<Option<Value>> {
    let records:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('title',p.title,'excerpt',p.excerpt,'content',p.content,'tags',p.tags,'doc',l.document,'topic',l.topic,'date',l.edition_date,'slug',p.slug,'ready',p.published AND l.status='published') FROM posts p FULL JOIN learn_editions l ON p.id=l.post_id WHERE p.slug=$1 OR l.edition_date=$2::text::date").bind(slug(e)).bind(field(e,"date")).fetch_all(db).await?;
    if records.is_empty() {
        return Ok(None);
    }
    let r = &records[0];
    let old = &r["doc"];
    validate(old).ok_or_else(conflict)?;
    if records.len() != 1
        || r["ready"] != true
        || r["slug"] != slug(e)
        || r["date"] != e["date"]
        || old["date"] != e["date"]
        || old["topic"] != e["topic"]
        || r["topic"] != old["topic"]
        || r["title"] != old["title"]
        || r["excerpt"] != old["excerpt"]
        || r["content"] != body(old)
        || r["tags"] != json!([topic(old), "AI技术精读", "自动发布"])
    {
        return Err(conflict());
    }
    Ok(Some(old.clone()))
}
async fn write(db: &PgPool, e: &Value, previous: Option<&str>) -> Result<Value> {
    validate(e).ok_or_else(bad)?;
    let key = slug(e);
    let old = current(db, e).await?;
    let mut changed = false;
    let tags = [topic(e).ok_or_else(bad)?, "AI技术精读", "自动发布"];
    match (old, previous) {
        (Some(old), _) if old == *e => {}
        (None, None) => {
            sources(e, false).await?;
            changed=sqlx::query("WITH p AS (INSERT INTO posts(slug,title,excerpt,content,tags,published,author_id)
VALUES($1,$2,$3,$4,$5,true,(SELECT id FROM users WHERE role='admin' ORDER BY id LIMIT 1))
ON CONFLICT(slug) DO NOTHING RETURNING id)
INSERT INTO learn_editions(post_id,edition_date,topic,document) SELECT id,$6::text::date,$7,$8 FROM p")
.bind(&key).bind(field(e,"title")).bind(field(e,"excerpt")).bind(body(e)).bind(&tags[..]).bind(field(e,"date")).bind(field(e,"topic")).bind(e).execute(db).await.map_err(db_error)?.rows_affected()==1
        }
        (Some(old), Some(prev)) => {
            let history = rows(&old["revisions"]);
            let Some((last, prefix)) = rows(&e["revisions"]).split_last() else {
                return Err(conflict());
            };
            if fingerprint(&old) != prev || prefix != history || last["previousFingerprint"] != prev
            {
                return Err(conflict());
            }
            sources(e, true).await?;
            changed=sqlx::query("WITH current AS (SELECT p.id FROM posts p JOIN learn_editions l ON l.post_id=p.id WHERE p.slug=$1 AND p.published AND l.status='published' AND l.edition_date=$2::text::date AND l.topic=$3 AND p.tags=$4 AND l.document=$5 AND p.content=$6 AND p.title=$7 AND p.excerpt=$8 FOR UPDATE OF p,l),
updated AS (UPDATE posts p SET title=$9,excerpt=$10,content=$11,updated_at=now() FROM current WHERE p.id=current.id RETURNING p.id)
UPDATE learn_editions l SET document=$12 FROM updated WHERE l.post_id=updated.id")
.bind(&key).bind(field(e,"date")).bind(field(e,"topic")).bind(&tags[..]).bind(&old).bind(body(&old)).bind(field(&old,"title")).bind(field(&old,"excerpt")).bind(field(e,"title")).bind(field(e,"excerpt")).bind(body(e)).bind(e).execute(db).await.map_err(db_error)?.rows_affected()==1
        }
        _ => return Err(conflict()),
    }
    if current(db, e).await?.as_ref() != Some(e) {
        return Err(conflict());
    }
    let mut reply = json!({"alreadyExists":!changed,"slug":key,"verified":true,"fingerprint":fingerprint(e),"dbStatus":"db_ready","cacheStatus":"unchanged","publicStatus":"public_pending"});
    reply[if previous.is_some() {
        "updated"
    } else {
        "created"
    }] = json!(changed);
    Ok(reply)
}
#[cfg(test)]
fn example() -> Value {
    serde_json::from_str(include_str!("../../../tests/edition.json")).unwrap()
}
#[test]
fn contract() {
    let mut v = example();
    assert!(validate(&v).is_some());
    assert_eq!(
        fingerprint(&v),
        "87fd5621cb044648b7285d333968a2cf57e3dc3a1b04c20ee6528854dd7d0012"
    );
    assert_eq!(
        format!("{:x}", Sha256::digest(body(&v))),
        "718acd08106433bcfc15fbb9cff403d6bf63750bcb5fcea28a93014c9498ed5d"
    );
    v["sources"][0]["url"] = json!("https://arxiv.org.evil.invalid/abs/2610.00001v1");
    assert!(validate(&v).is_none());
    let key = "z".repeat(32);
    let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).unwrap();
    mac.update(b"1800000000.{}");
    let tag = format!("{:x}", mac.finalize().into_bytes());
    assert!(verify(&key, "1800000000", &tag, b"{}", 1800000000).is_ok());
    assert!(verify(&key, "1800000000", &tag, b"[]", 1800000000).is_err());
    assert!(verify(&key, "1800000000", &tag, b"{}", 1800000121).is_err());
}
#[cfg(test)]
pub(crate) async fn roundtrip(db: &PgPool) {
    let mut v = example();
    let prev = fingerprint(&v);
    assert_eq!(write(db, &v, None).await.ok().unwrap()["created"], true);
    assert_eq!(write(db, &v, None).await.ok().unwrap()["created"], false);
    v["title"] = json!("面向智能体系统的第二版工程实践与方法解析");
    v["revisions"] = json!([{"number":1,"previousFingerprint":prev,"correctedAt":"2026-10-09T01:00:00Z","summary":"补充修订时的标题及测试数据说明"}]);
    assert!(write(db, &v, Some(&"b".repeat(64))).await.is_err());
    assert_eq!(
        write(db, &v, Some(&prev)).await.ok().unwrap()["updated"],
        true
    );
    assert!(
        article(db, &slug(&v))
            .await
            .ok()
            .unwrap()
            .unwrap()
            .into_string()
            .contains(&fingerprint(&v))
    );
    sqlx::query("DELETE FROM posts WHERE slug=$1 AND title=$2")
        .bind(slug(&v))
        .bind(field(&v, "title"))
        .execute(db)
        .await
        .unwrap();
}
