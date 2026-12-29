//! Account endpoints share the operation contracts used by the Rust UI.
use crate::{session::Auth, *};
use axum::{
    Extension,
    body::Body,
    extract::{ConnectInfo, RawQuery, State},
    http::HeaderMap,
};
use maud::html;
use std::net::SocketAddr;
pub(crate) mod social;
pub fn routes() -> Router<PgPool> {
    Router::new()
        .route("/notifications", get(notifications))
        .route("/api/notifications", get(handle).post(handle))
        .route("/api/notifications/read-all", axum::routing::post(handle))
        .route("/api/notifications/unread-count", get(handle))
        .route("/api/bookmarks", get(handle).post(handle))
        .route("/api/follows", get(handle).post(handle))
        .route("/api/reactions", get(handle).post(handle))
        .route("/api/points", get(handle))
        .route("/api/research/points", get(handle).post(handle))
        .route("/api/user/posts", get(handle))
        .route("/api/user/liked-posts", get(handle))
}
async fn handle(
    State(public): State<PgPool>,
    Extension(auth): Extension<Auth>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    uri: axum::http::Uri,
    method: axum::http::Method,
    h: HeaderMap,
    body: Body,
) -> Result<Response> {
    let write = method == axum::http::Method::POST;
    let op = match (uri.path(), write) {
        ("/api/notifications", false) => "notifications.list",
        ("/api/notifications", true) => "notifications.read",
        ("/api/notifications/read-all", true) => "notifications.all",
        ("/api/notifications/unread-count", false) => "notifications.count",
        ("/api/bookmarks", false) => "bookmark.get",
        ("/api/bookmarks", true) => "bookmark.toggle",
        ("/api/reactions", false) => "reaction.get",
        ("/api/reactions", true) => "reaction.toggle",
        ("/api/follows", false) => "follow.get",
        ("/api/follows", true) => "follow.toggle",
        ("/api/points", false) => "points",
        ("/api/research/points", true) => "research.charge",
        ("/api/research/points", false) => "research.points",
        ("/api/user/posts", false) => "user.posts",
        ("/api/user/liked-posts", false) => "user.likes",
        _ => return Err(missing()),
    };
    let mut input = json!({"op":op,"query":crate::routes::params(uri.query().map(str::to_owned))});
    let access = run("api.access", &input)?;
    let mut pool = &public;
    if write {
        auth.config()?.guard(&h)?
    }
    if access != "public"
        && let Some(c) = auth.0.as_deref()
    {
        match c.actor(&h).await {
            Ok(actor) => {
                input["actor"] = actor.id.into();
                pool = &c.db;
                if write
                    && h.get("x-account-id")
                        .is_some_and(|v| v != actor.id.to_string().as_str())
                {
                    return Err(session::denied());
                }
            }
            Err(Failure(StatusCode::UNAUTHORIZED, _)) => {}
            Err(e) => return Err(e),
        }
    }
    let mut plan = run("api.begin", &input)?;
    if write {
        if plan["read"] == "optional-charge" {
            let bytes = axum::body::to_bytes(body, 4096)
                .await
                .map_err(|_| Failure(StatusCode::PAYLOAD_TOO_LARGE, "请求体过大"))?;
            input["body"] = if bytes.is_empty() {
                json!({"requestId":sqlx::query_scalar::<_,String>("SELECT gen_random_uuid()::text").fetch_one(pool).await?})
            } else {
                serde_json::from_slice(&bytes)
                    .map_err(|_| Failure(StatusCode::BAD_REQUEST, "无效 JSON"))?
            };
            plan = run("api.begin", &input)?;
        } else if plan["read"] == "json" {
            input["body"] = workspace::body(body, 4 * 1024 * 1024).await?;
            plan = run("api.begin", &input)?;
        } else {
            axum::body::to_bytes(body, 4 * 1024 * 1024)
                .await
                .map_err(|_| Failure(StatusCode::PAYLOAD_TOO_LARGE, "请求体过大"))?;
        }
    }
    if plan["status"].is_number() {
        return workspace::reply(plan);
    }
    if plan["quota"] == "interaction" {
        let c = auth.config()?;
        let addr = peer.ok_or_else(session::unavailable)?.0.0.ip();
        likes::attempts(
            pool,
            &c.throttle,
            "interaction",
            &input["actor"].to_string(),
            &addr.to_string(),
            60,
            120,
            60,
        )
        .await?;
    }
    let mut values = Vec::new();
    for call in rows(&plan["calls"]) {
        let a = &call[1];
        let key = call[0].as_str().ok_or_else(missing)?;
        let id = || social::int(a, 0);
        let result=match key{
            "getNotifications"=>Value::Array(list(pool,id()?,a[1].as_i64().ok_or_else(missing)?,a[2].as_i64().ok_or_else(missing)?,false).await?),
            "getUnreadNotificationCount"=>json!(sqlx::query_scalar::<_,i64>("SELECT count(*) FROM notifications WHERE user_id=$1 AND NOT is_read").bind(id()?).fetch_one(pool).await?),
            "markNotificationAsRead"=>json!(sqlx::query("UPDATE notifications SET is_read=true WHERE user_id=$1 AND id::text=$2 AND NOT is_read")
                .bind(social::int(a,1)?).bind(a[0].as_str()).execute(pool).await?.rows_affected()==1),
            "markAllNotificationsAsRead"=>json!(sqlx::query("UPDATE notifications SET is_read=true WHERE user_id=$1 AND NOT is_read").bind(id()?).execute(pool).await?.rows_affected()),
            "chargeResearch"=>charge(pool,id()?,a[1].as_str().ok_or_else(missing)?,social::int(a,2)?).await?,
            "getPoints"=>json!(sqlx::query_scalar::<_,i32>("SELECT coalesce(points,0) FROM users WHERE id=$1").bind(id()?).fetch_optional(pool).await?.unwrap_or(0)),
            "getPointHistory"=>Value::Array(sqlx::query_scalar("SELECT to_jsonb(p) FROM point_transactions p WHERE user_id=$1 ORDER BY created_at DESC LIMIT 30").bind(id()?).fetch_all(pool).await?),
            _=>social::execute(pool,key,a).await?
        };
        if plan["passthrough"] == true {
            return Ok(Json(result).into_response());
        }
        values.push(result)
    }
    workspace::reply(run(
        "api.finish",
        &json!({"op":op,"context":plan["context"],"values":values}),
    )?)
}
async fn charge(pool: &PgPool, uid: i32, request: &str, cost: i32) -> Result<Value> {
    let mut tx = pool.begin().await?;
    let slug = format!("research_{uid}_{request}");
    let mut remaining =
        sqlx::query_scalar::<_, i32>("SELECT coalesce(points,0) FROM users WHERE id=$1 FOR UPDATE")
            .bind(uid)
            .fetch_one(&mut *tx)
            .await?;
    let mut paid=sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM point_transactions WHERE user_id=$1 AND reason='deep_research' AND ref_slug=$2)").bind(uid).bind(&slug).fetch_one(&mut *tx).await?;
    if !paid && remaining >= cost {
        remaining =
            sqlx::query_scalar("UPDATE users SET points=points-$2 WHERE id=$1 RETURNING points")
                .bind(uid)
                .bind(cost)
                .fetch_one(&mut *tx)
                .await?;
        sqlx::query("INSERT INTO point_transactions(user_id,amount,reason,ref_slug) VALUES ($1,$2,'deep_research',$3)").bind(uid).bind(-cost).bind(&slug).execute(&mut *tx).await?;
        paid = true;
    }
    tx.commit().await?;
    Ok(json!({"paid":paid,"remaining":remaining,"refSlug":slug}))
}
async fn list(
    pool: &PgPool,
    id: i32,
    limit: i64,
    offset: i64,
    display: bool,
) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar("SELECT to_jsonb(n) || CASE WHEN $4 THEN jsonb_build_object('age',floor(extract(epoch FROM now()-n.created_at))::bigint,'date',to_char(n.created_at AT TIME ZONE 'Asia/Shanghai','FMMM月FMDD日')) ELSE '{}'::jsonb END
        FROM (SELECT id,user_id,type,title,content,link,is_read,created_at FROM notifications WHERE user_id=$1 ORDER BY created_at DESC,id DESC LIMIT $2 OFFSET $3) n")
        .bind(id).bind(limit).bind(offset).bind(display).fetch_all(pool).await?)
}
async fn notifications(
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    RawQuery(q): RawQuery,
) -> Result<Response> {
    let c = auth.config()?;
    let actor = match c.actor(&h).await {
        Ok(a) => a,
        Err(Failure(StatusCode::UNAUTHORIZED, _)) => {
            return Ok(Redirect::temporary("/login?callbackUrl=/notifications").into_response());
        }
        Err(e) => return Err(e),
    };
    let page = crate::routes::params(q)["page"]
        .as_str()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(1)
        .max(1);
    let page = if h
        .get("x-account-id")
        .is_some_and(|v| v == actor.id.to_string().as_str())
    {
        page.min(500)
    } else {
        1
    };
    let limit = i64::from(page) * 20;
    let rows = list(&c.db, actor.id, limit, 0, true).await?;
    let n = rows.len();
    let content = layout::view(
        "ui.notifications",
        json!({"rows":rows,"more":n==limit as usize&&page<500}),
        |slot| {
            let (name, class) = match slot {
                "back" => ("arrow-left", "w-3.5 h-3.5"),
                "check" => ("check-check", "w-3.5 h-3.5"),
                "comment" => ("message-circle", "w-5 h-5 text-blue-600"),
                "article" => ("file-text", "w-5 h-5 text-violet-600"),
                "points" => ("coins", "w-5 h-5 text-amber-600"),
                "bell" => ("bell", "w-5 h-5 text-gray-600"),
                _ => ("inbox", "w-7 h-7 text-gray-300"),
            };
            layout::icon(name, class)
        },
    )?;
    Ok(layout::page(
        "/notifications",
        "通知中心 · MindStack",
        html! {div id="notifications" data-owner=(actor.id) data-page=(page){(content)}},
    )?
    .into_response())
}
