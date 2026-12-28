//! The main pool always stays read-only. Public likes require an explicitly
//! configured writer, the exact browser origin and a shared throttle secret.
use crate::*;
use axum::{
    Extension,
    extract::{ConnectInfo, Path as Param},
    http::HeaderMap,
};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::{net::SocketAddr, sync::Arc};

#[derive(Clone)]
pub struct Writer(Option<Arc<Config>>);
struct Config {
    pool: PgPool,
    origin: String,
    secret: String,
}
impl Writer {
    pub async fn from_env() -> std::result::Result<Self, Box<dyn std::error::Error>> {
        let Ok(db) = env::var("MINDSTACK_LIKES_DATABASE_URL") else {
            return Ok(Self(None));
        };
        let origin = env::var("MINDSTACK_ORIGIN")?;
        let url = url::Url::parse(&origin)?;
        if !matches!(url.scheme(), "http" | "https") || url.origin().ascii_serialization() != origin
        {
            return Err("Invalid MINDSTACK_ORIGIN".into());
        }
        let secret = env::var("AUTH_RATE_LIMIT_SECRET")?;
        if secret.trim().is_empty() {
            return Err("Missing rate limit secret".into());
        }
        let pool = PgPoolOptions::new()
            .max_connections(3)
            .acquire_timeout(Duration::from_secs(5))
            .connect(&db)
            .await?;
        Ok(Self(Some(Arc::new(Config {
            pool,
            origin,
            secret,
        }))))
    }
}
async fn quota(config: &Config, ip: &str) -> Result<()> {
    attempts(
        &config.pool,
        &config.secret,
        "gallery-like",
        ip,
        ip,
        10,
        10,
        60,
    )
    .await
}
pub async fn attempts(
    pool: &PgPool,
    secret: &str,
    action: &str,
    identity: &str,
    ip: &str,
    account_max: i32,
    ip_max: i32,
    seconds: i32,
) -> Result<()> {
    // Direct peer only, never trust forwarded client headers.
    let mut allowed = true;
    for (suffix, value, max) in [("account", identity, account_max), ("ip", ip, ip_max)] {
        let scope = format!("{action}.{suffix}");
        let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC key");
        mac.update(format!("{scope}\0{value}").as_bytes());
        let hash = format!("{:x}", mac.finalize().into_bytes());
        let count:i32=sqlx::query_scalar("INSERT INTO auth_rate_limits (scope,subject_hash,window_started_at,hit_count)
            VALUES ($1,$2,now(),1) ON CONFLICT (scope,subject_hash) DO UPDATE SET
            hit_count=CASE WHEN auth_rate_limits.window_started_at<=now()-($3::int * interval '1 second') THEN 1 ELSE auth_rate_limits.hit_count+1 END,
            window_started_at=CASE WHEN auth_rate_limits.window_started_at<=now()-($3::int * interval '1 second') THEN now() ELSE auth_rate_limits.window_started_at END
            RETURNING hit_count").bind(scope).bind(hash).bind(seconds).fetch_one(pool).await?;
        allowed &= count <= max;
    }
    if !allowed {
        return Err(Failure(
            StatusCode::TOO_MANY_REQUESTS,
            "操作太频繁，请稍后再试",
        ));
    }
    Ok(())
}
pub async fn like(
    Extension(writer): Extension<Writer>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Param(id): Param<String>,
    headers: HeaderMap,
    body: axum::body::Body,
) -> Result<Response> {
    let config = writer
        .0
        .ok_or(Failure(StatusCode::SERVICE_UNAVAILABLE, "未启用点赞写入"))?;
    let get = |key: &str| headers.get(key).and_then(|h| h.to_str().ok());
    let limit = 4 * 1024 * 1024;
    let rejected = run(
        "http.guard",
        &json!({"enforce":true,"target":config.origin,"site":get("sec-fetch-site"),"source":get("origin"),"length":get("content-length"),"cookie":headers.contains_key("cookie"),"limit":limit}),
    )?;
    if rejected[0] == 413 {
        return Err(Failure(
            StatusCode::PAYLOAD_TOO_LARGE,
            "请求体过大或长度无效",
        ));
    }
    if !rejected.is_null() || get("origin") != Some(config.origin.as_str()) {
        return Err(Failure(StatusCode::FORBIDDEN, "跨站写入请求被拒绝"));
    }
    axum::body::to_bytes(body, limit)
        .await
        .map_err(|_| Failure(StatusCode::PAYLOAD_TOO_LARGE, "请求体过大"))?;
    let plan = run(
        "api.begin",
        &json!({"op":"gallery.like","params":{"id":id}}),
    )?;
    let id = plan["calls"][0][1][0]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .ok_or(Failure(StatusCode::BAD_REQUEST, "无效 ID"))?;
    quota(&config, &peer.ip().to_string()).await?;
    let likes: i32 = sqlx::query_scalar(
        "UPDATE gallery_images SET likes=coalesce(likes,0)+1 WHERE id=$1 RETURNING likes",
    )
    .bind(id)
    .fetch_optional(&config.pool)
    .await?
    .ok_or(Failure(StatusCode::NOT_FOUND, "图片不存在"))?;
    let reply = run("api.finish", &json!({"op":"gallery.like","values":[likes]}))?;
    Ok(Json(reply["body"].clone()).into_response())
}
