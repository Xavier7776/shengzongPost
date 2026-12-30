use crate::{
    session::{self, Auth, Config},
    *,
};
use axum::{
    Extension,
    body::Body,
    extract::{ConnectInfo, Query},
    http::{HeaderMap, Uri},
    routing::post,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, net::SocketAddr};
mod backup;
mod collection;
mod desk;
mod inbox;
mod learning;
pub(crate) use learning::assess_quiz;
pub(crate) mod pages;
mod storage;
type Params = Query<HashMap<String, String>>;
const VISITOR: &str = "study-visitor";
pub fn routes() -> Router<PgPool> {
    Router::new()
        .route("/notes", get(pages::notes))
        .route(
            "/api/admin/notes/learn",
            get(learning::read).post(learning::write),
        )
        .route("/api/admin/notes/analyze", post(learning::write))
        .route("/api/admin/notes/insights", post(learning::write))
        .route("/api/admin/notes/format", post(learning::write))
        .route("/api/admin/questions/format", post(learning::write))
        .route("/api/admin/study-plan/ai", post(learning::write))
        .route("/api/admin/desk-read", post(desk::read))
        .route("/api/admin/desk-sync", post(desk::sync))
        .route("/study/questions", get(pages::questions))
        .route("/study/questions/experiments", get(pages::questions))
        .route(
            "/api/admin/notes/inbox",
            get(inbox::read).post(inbox::write),
        )
        .route("/api/admin/notes/session", post(start))
        .route("/api/admin/notes/recovery", post(collection::handle))
        .route("/api/admin/notes/library", post(collection::handle))
        .route("/api/admin/notes", get(read).post(write))
        .route("/api/admin/questions", get(read).post(write))
}
fn invalid() -> Failure {
    Failure(StatusCode::BAD_REQUEST, "内容格式有误，请检查后重试。")
}
fn conflict() -> Failure {
    Failure(
        StatusCode::CONFLICT,
        "内容已变更，请先保留本地修改，再刷新页面。",
    )
}
fn ai_available(id: i32) -> bool {
    (id > 0 || std::env::var("NOTES_GUEST_AI").as_deref() == Ok("true"))
        && std::env::var("OPENCODE_GO_API_KEY").is_ok_and(|key| !key.trim().is_empty())
}
pub(crate) async fn admin(c: &Config, h: &HeaderMap) -> Result<i32> {
    let a = c.actor(h).await?;
    if !a.admin {
        return Err(session::denied());
    }
    Ok(a.id)
}
async fn owner(c: &Config, h: &HeaderMap, bank: bool) -> Result<i32> {
    match admin(c, h).await {
        Err(Failure(StatusCode::UNAUTHORIZED, _)) if !bank => {}
        other => return other,
    }
    let token = session::cookie(h, VISITOR)
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(session::denied)?;
    sqlx::query_scalar("SELECT id::int FROM study_note_spaces WHERE visitor_hash=$1 AND id<0")
        .bind(format!("{:x}", Sha256::digest(token)))
        .fetch_optional(&c.db)
        .await?
        .ok_or_else(session::denied)
}
async fn start(
    Extension(auth): Extension<Auth>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
) -> Result<Response> {
    let c = auth.config()?;
    c.guard(&h)?;
    let mut token = None;
    let id = match owner(c, &h, false).await {
        Ok(id) => id,
        Err(Failure(StatusCode::UNAUTHORIZED, _)) => {
            likes::attempts(
                &c.db,
                &c.throttle,
                "note-guest",
                "visitors",
                &peer.ip().to_string(),
                300,
                12,
                60,
            )
            .await?;
            let t: String = session::random::<32>()?
                .iter()
                .map(|n| format!("{n:02x}"))
                .collect();
            let id = sqlx::query_scalar(
                "INSERT INTO study_note_spaces(visitor_hash) VALUES($1) RETURNING id::int",
            )
            .bind(format!("{:x}", Sha256::digest(&t)))
            .fetch_one(&c.db)
            .await?;
            token = Some(t);
            id
        }
        Err(e) => return Err(e),
    };
    let entries = storage::entries(&c.db, id).await?;
    let initial = if let Some(first) = entries.first() {
        storage::note(&c.db, id, field(first, "id")).await?
    } else {
        Value::Null
    };
    let mut r = Json(
        json!({"owner":id,"entries":entries,"initial":initial,"aiAvailable":ai_available(id)}),
    )
    .into_response();
    if let Some(t) = token {
        c.set_cookie(&mut r, VISITOR, &t, 365 * 86400)?
    }
    Ok(r)
}
fn image_bytes(data: &str) -> Result<(&'static str, Vec<u8>)> {
    let (prefix, encoded) = data.split_once(',').ok_or_else(invalid)?;
    let mime = match prefix {
        "data:image/png;base64" => "image/png",
        "data:image/jpeg;base64" => "image/jpeg",
        "data:image/webp;base64" => "image/webp",
        _ => return Err(invalid()),
    };
    Ok((mime, STANDARD.decode(encoded).map_err(|_| invalid())?))
}
// Bound decoded memory before allocating pixels. Match the existing RGBA fingerprint.
async fn fingerprint(data: &str) -> Result<String> {
    use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};
    static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
    if data.len() > 3_600_000 {
        return Err(invalid());
    }
    let permit = SLOTS.acquire().await.map_err(|_| invalid())?;
    let (mime, bytes) = image_bytes(data)?;
    tokio::task::spawn_blocking(move || {
        let _hold = permit;
        let fmt = image::guess_format(&bytes).map_err(|_| invalid())?;
        if fmt.to_mime_type() != mime {
            return Err(invalid());
        }
        let reader = ImageReader::with_format(std::io::Cursor::new(&bytes), fmt);
        match fmt {
            ImageFormat::WebP
                if bytes.get(12..16) == Some(b"VP8X")
                    && bytes.get(20).is_some_and(|v| v & 2 != 0) =>
            {
                return Err(invalid());
            }
            ImageFormat::Png if bytes.windows(4).any(|w| w == b"acTL") => return Err(invalid()),
            _ => {}
        }
        let mut decoder = reader.into_decoder().map_err(|_| invalid())?;
        let (w, h) = decoder.dimensions();
        if w.saturating_mul(h) > 16_000_000 {
            return Err(invalid());
        }
        let orientation = decoder.orientation().map_err(|_| invalid())?;
        let mut img = DynamicImage::from_decoder(decoder).map_err(|_| invalid())?;
        img.apply_orientation(orientation);
        let mut hash = Sha256::new();
        hash.update(format!("{}x{}:", img.width(), img.height()));
        hash.update(img.into_rgba8().as_raw());
        Ok(format!("{:x}", hash.finalize()))
    })
    .await
    .map_err(|_| invalid())?
}
async fn read(
    Extension(auth): Extension<Auth>,
    uri: Uri,
    h: HeaderMap,
    Query(params): Params,
) -> Result<Response> {
    let c = auth.config()?;
    let bank = uri.path().ends_with("questions");
    let uid = owner(c, &h, bank).await?;
    let mut q = json!(params);
    for k in ["revision", "index"] {
        if let Some(n) = q[k].as_str() {
            q[k] = json!(n.parse::<u32>().map_err(|_| invalid())?)
        }
    }
    let action = run(
        "private.read",
        &json!({"target":if bank{"questions"}else{"notes"},"query":q}),
    )?;
    let id = field(&q, "id");
    let result=match field(&action,"type"){
 "note"=>storage::note(&c.db,uid,id).await?,
 "images"|"image" if bank=>{
 let images:Value=sqlx::query_scalar("SELECT images FROM private_questions WHERE user_id=$1 AND id=$2::text::uuid AND revision=$3")
 .bind(uid).bind(id).bind(q["revision"].as_i64().unwrap() as i32).fetch_optional(&c.db).await?.ok_or_else(missing)?;
 if action["type"]=="images"{return Ok(Json(images).into_response())}
 images[field(&q,"side")][q["index"].as_u64().unwrap() as usize].clone()
 }
 "image"=>sqlx::query_scalar("SELECT to_jsonb(image) FROM study_note_images i JOIN study_live_notes n ON n.id=i.note_id AND n.user_id=i.user_id WHERE n.user_id=$1 AND n.id=$2::text::uuid AND i.id=$3::text::uuid AND i.removed_at IS NULL")
 .bind(uid).bind(id).bind(field(&q,"imageId")).fetch_optional(&c.db).await?.ok_or_else(missing)?,
 _=>return Err(invalid())
 };
    if action["type"] == "image" {
        let (mime, data) = image_bytes(result.as_str().ok_or_else(missing)?)?;
        return Ok(([(header::CONTENT_TYPE, mime)], data).into_response());
    }
    Ok(Json(result).into_response())
}
async fn write(
    Extension(auth): Extension<Auth>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    uri: Uri,
    h: HeaderMap,
    raw: Body,
) -> Result<Json<Value>> {
    let c = auth.config()?;
    c.guard(&h)?;
    let bank = uri.path().ends_with("questions");
    let uid = owner(c, &h, bank).await?;
    let b = workspace::body(raw, 4 * 1024 * 1024).await?;
    let action = run(
        "private.request",
        &json!({"owner":uid,"target":if bank{"questions"}else{"notes"},"body":b,"length":b["draft"].to_string().encode_utf16().count()}),
    )?;
    let op = field(&action, "type");
    match op {
        "denied" => return Err(session::denied()),
        "invalid" => return Err(invalid()),
        "attach" => {
            likes::attempts(
                &c.db,
                &c.throttle,
                "upload",
                &uid.to_string(),
                &peer.ip().to_string(),
                30,
                60,
                3600,
            )
            .await?
        }
        _ => {}
    }
    let rev = i32::try_from(b["revision"].as_i64().unwrap_or(0)).map_err(|_| invalid())?;
    let id = field(&b, "id");
    if bank {
        storage::question(&c.db, uid, id, rev, op, &b, &action["draft"])
            .await
            .map(Json)
    } else {
        storage::change(&c.db, uid, id, rev, op, &b).await.map(Json)
    }
}
