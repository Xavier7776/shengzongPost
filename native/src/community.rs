use crate::{session::Auth, *};
use axum::{
    Extension,
    body::Body,
    extract::{ConnectInfo, Path as Param, RawQuery, State},
    http::{HeaderMap, Method, Uri},
    routing::post,
};
use std::net::SocketAddr;
mod about;
mod profile;
mod research;
mod services;
mod views;
pub fn routes() -> Router<PgPool> {
    Router::new()
        .route("/skills/research", get(research::page))
        .route("/admin/learn", get(views::learn))
        .route("/admin/learn/archive", get(views::learn))
        .route("/learn", get(|| async { Redirect::temporary("/blog") }))
        .route("/projects", get(profile::profile))
        .route("/api/contact", post(session::identity::contact))
        .route("/profile", get(profile::settings))
        .route("/profile/{userId}", get(profile::profile))
        .route(
            "/api/user/profile",
            get(profile::get).patch(profile::update),
        )
        .route("/dashboard", get(views::center))
        .route("/dashboard/new", get(views::editor))
        .route("/dashboard/edit", get(views::center))
        .route("/dashboard/edit/{slug}", get(views::editor))
        .route("/api/edit-requests", get(submissions).post(write))
        .route("/api/edit-requests/my/{id}", get(detail))
        .route(
            "/api/comments",
            get(routes::comments).post(write).patch(write),
        )
        .route("/api/posts/view", post(write))
        .route("/api/newsletter", post(write))
        .route("/api/analytics/track", post(services::visit))
        .route("/api/security/csp-report", post(services::csp))
        .route("/api/research/ws-url", get(services::research))
        .route(
            "/api/research/reports",
            get(services::research).post(services::research),
        )
        .route(
            "/api/research/reports/{id}",
            get(services::research).delete(services::research),
        )
        .route("/api/download", get(pages::asset::download))
}
fn bad() -> Failure {
    Failure(StatusCode::BAD_REQUEST, "请核对提交内容。")
}
fn login() -> Response {
    Redirect::temporary("/login").into_response()
}
fn id(v: &Value) -> Result<i32> {
    v.as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .filter(|&id| id > 0)
        .ok_or_else(bad)
}
async fn history(db: &PgPool, uid: i32) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar("SELECT to_jsonb(a) FROM (SELECT r.*,u.name AS user_name,u.avatar AS user_avatar,coalesce(p.title,r.title) AS post_title FROM post_edit_requests r JOIN users u ON u.id=r.user_id LEFT JOIN posts p ON p.slug=r.post_slug WHERE r.user_id=$1 ORDER BY r.created_at DESC) a").bind(uid).fetch_all(db).await?)
}
async fn mine(db: &PgPool, uid: i32, rid: i32) -> Result<Value> {
    sqlx::query_scalar(
        "SELECT to_jsonb(r) FROM post_edit_requests r WHERE r.user_id=$1 AND r.id=$2",
    )
    .bind(uid)
    .bind(rid)
    .fetch_optional(db)
    .await?
    .ok_or_else(missing)
}
async fn submissions(Extension(auth): Extension<Auth>, h: HeaderMap) -> Result<Json<Vec<Value>>> {
    let c = auth.config()?;
    let uid = c.actor(&h).await?.id;
    Ok(Json(history(&c.db, uid).await?))
}
async fn detail(
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    Param(rid): Param<i32>,
) -> Result<Json<Value>> {
    let c = auth.config()?;
    let uid = c.actor(&h).await?.id;
    Ok(Json(mine(&c.db, uid, rid).await?))
}
async fn submit(db: &PgPool, uid: i32, d: &Value) -> Result<Value> {
    let slug = field(d, "post_slug");
    let key = slug.strip_prefix("__new__:").unwrap_or(slug);
    if key.trim().is_empty()
        || key.encode_utf16().count() > 160
        || matches!(key, "." | "..")
        || key.contains(['/', '\\', '?', '#'])
        || field(d, "title").encode_utf16().count() > 300
    {
        return Err(bad());
    }
    let cover = d["cover_image"].as_str().filter(|s| !s.is_empty());
    if cover.is_some_and(|s| layout::media(s).is_empty()) {
        return Err(bad());
    }
    let tags: Vec<_> = rows(&d["tags"]).iter().filter_map(Value::as_str).collect();
    if tags.len() > 30 || tags.iter().any(|s| s.encode_utf16().count() > 100) {
        return Err(bad());
    }
    let previous = if d["from_id"].is_null() {
        None
    } else {
        Some(id(&d["from_id"])?)
    };
    sqlx::query_scalar("WITH target AS (SELECT 1 WHERE $1 OR EXISTS(SELECT 1 FROM posts WHERE slug=$2 AND published AND author_id=$3)),
 removed AS (DELETE FROM post_edit_requests WHERE id=$4 AND user_id=$3 AND status='rejected' AND EXISTS(SELECT 1 FROM target) RETURNING id)
 INSERT INTO post_edit_requests(post_slug,user_id,title,excerpt,content,tags,cover_image)
 SELECT $2,$3,$5,$6,$7,$8,$9 WHERE EXISTS(SELECT 1 FROM target) AND ($4 IS NULL OR EXISTS(SELECT 1 FROM removed)) RETURNING to_jsonb(post_edit_requests)")
 .bind(slug.starts_with("__new__:")).bind(slug).bind(uid).bind(previous).bind(field(d,"title")).bind(field(d,"excerpt")).bind(field(d,"content")).bind(tags).bind(cover).fetch_optional(db).await?.ok_or(Failure(StatusCode::CONFLICT,"文章不属于本人，或原申请不存在或尚未拒绝。"))
}
async fn toggle(db: &PgPool, uid: i32, cid: i32) -> Result<Value> {
    let mut tx = db.begin().await?;
    sqlx::query_scalar::<_,i32>("SELECT c.id FROM comments c JOIN posts p ON c.post_slug=p.slug WHERE c.id=$1 AND c.status='approved' AND p.published FOR UPDATE OF c").bind(cid).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    let liked = sqlx::query("DELETE FROM comment_likes WHERE comment_id=$1 AND user_id=$2")
        .bind(cid)
        .bind(uid)
        .execute(&mut *tx)
        .await?
        .rows_affected()
        == 0;
    if liked {
        sqlx::query("INSERT INTO comment_likes(comment_id,user_id) VALUES($1,$2)")
            .bind(cid)
            .bind(uid)
            .execute(&mut *tx)
            .await?;
    }
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM comment_likes WHERE comment_id=$1")
        .bind(cid)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(json!({"liked":liked,"count":count}))
}
async fn view(db: &PgPool, uid: Option<i32>, slug: &str) -> Result<bool> {
    let mut tx = db.begin().await?;
    if let Some(uid) = uid {
        sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
            .bind(uid)
            .execute(&mut *tx)
            .await?;
    }
    let published = sqlx::query(
        "UPDATE posts SET view_count=coalesce(view_count,0)+1 WHERE slug=$1 AND published",
    )
    .bind(slug)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1;
    let mut added = false;
    if let Some(uid) = uid
        && published
    {
        added=sqlx::query("WITH marked AS(INSERT INTO point_read_log(user_id,post_slug) VALUES($1,$2) ON CONFLICT DO NOTHING RETURNING user_id),
 changed AS(UPDATE users SET points=points+2 WHERE id IN(SELECT user_id FROM marked) AND NOT EXISTS(SELECT 1 FROM point_transactions WHERE user_id=$1 AND reason='read_post' AND ref_slug=$2) RETURNING id)
 INSERT INTO point_transactions(user_id,amount,reason,ref_slug) SELECT id,2,'read_post',$2 FROM changed").bind(uid).bind(slug).execute(&mut *tx).await?.rows_affected()==1
    }
    tx.commit().await?;
    Ok(added)
}
async fn write(
    auth: Option<Extension<Auth>>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    uri: Uri,
    method: Method,
    h: HeaderMap,
    raw: Body,
) -> Result<Response> {
    let Extension(auth) = auth.ok_or_else(session::denied)?;
    let c = auth.config()?;
    c.guard(&h)?;
    let (op, quota, limits) = match (uri.path(), method) {
        ("/api/edit-requests", _) => ("edit.create", "submission", (5, 15, 3600)),
        ("/api/newsletter", _) => ("newsletter", "newsletter", (5, 5, 60)),
        ("/api/posts/view", _) => ("post.view", "post-view", (60, 120, 60)),
        ("/api/comments", Method::PATCH) => ("comment.like", "interaction", (60, 120, 60)),
        _ => ("comment.create", "comment", (10, 30, 600)),
    };
    let uid = match c.actor(&h).await {
        Ok(user) => Some(user.id),
        Err(Failure(StatusCode::UNAUTHORIZED, _)) if matches!(op, "newsletter" | "post.view") => {
            None
        }
        Err(e) => return Err(e),
    };
    if h.get("x-account-id").is_some_and(|v| {
        uid.is_none() || v.to_str().ok().and_then(|v| v.parse::<i32>().ok()) != uid
    }) {
        return Err(session::denied());
    }
    let cap = match op {
        "newsletter" => 4096,
        "edit.create" => 4 * 1024 * 1024,
        _ => 65536,
    };
    let body = workspace::body(raw, cap).await?;
    let plan = run("api.begin", &json!({"op":op,"actor":uid,"body":body}))?;
    if plan.get("status").is_some() {
        return workspace::reply(plan);
    }
    let ip = peer.ok_or_else(session::unavailable)?.0.0.ip().to_string();
    let identity = if op == "newsletter" {
        field(&plan, "key").to_string()
    } else {
        uid.map(|i| i.to_string()).unwrap_or_else(|| ip.clone())
    };
    likes::attempts(
        &c.db,
        &c.throttle,
        quota,
        &identity,
        &ip,
        limits.0,
        limits.1,
        limits.2,
    )
    .await?;
    let db = &c.db;
    let args = &plan["calls"][0][1];
    let values = match op {
        "newsletter" => {
            let n = sqlx::query(
                "INSERT INTO newsletter_subscribers(email) VALUES($1) ON CONFLICT DO NOTHING",
            )
            .bind(args[0].as_str())
            .execute(db)
            .await?
            .rows_affected();
            json!([{"alreadySubscribed":n==0}])
        }
        "edit.create" => json!([submit(db, uid.ok_or_else(session::denied)?, &args[0]).await?]),
        "comment.like" => {
            return Ok(
                Json(toggle(db, uid.ok_or_else(session::denied)?, id(&args[0])?).await?)
                    .into_response(),
            );
        }
        "comment.create" => {
            let d = &args[0];
            let parent = if d["parent_id"].is_null() {
                None
            } else {
                Some(id(&d["parent_id"])?)
            };
            let n=sqlx::query("INSERT INTO comments(post_slug,user_id,user_name,content,parent_id)
 SELECT $1,id,name,$3,$4 FROM users WHERE id=$2 AND EXISTS(SELECT 1 FROM posts WHERE slug=$1 AND published) AND ($4::int IS NULL OR EXISTS(SELECT 1 FROM comments WHERE id=$4 AND post_slug=$1 AND status='approved'))")
 .bind(field(d,"post_slug")).bind(uid).bind(field(d,"content")).bind(parent).execute(db).await?.rows_affected();
            if n == 0 {
                return Err(missing());
            }
            json!([null])
        }
        _ => json!([
            null,
            view(db, uid, args[0].as_str().ok_or_else(bad)?).await?
        ]),
    };
    workspace::reply(run("api.finish", &json!({"op":op,"values":values}))?)
}
