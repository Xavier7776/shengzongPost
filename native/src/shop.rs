//! Catalogue and transactional point purchases. SQL identifiers below
//! come exclusively from the two static product definitions.
use crate::{session::Auth, *};
use axum::{Extension, body::Body, extract::State, http::HeaderMap};
use maud::{Markup, html};
use sqlx::Row;
mod display;
pub(crate) use display::decorated;

struct Kind {
    tab: &'static str,
    table: &'static str,
    purchases: &'static str,
    column: &'static str,
    selected: &'static str,
    reason: &'static str,
    item: &'static str,
    prefix: &'static str,
}
const FRAMES: Kind = Kind {
    tab: "frames",
    table: "avatar_frames",
    purchases: "user_frames",
    column: "frame_id",
    selected: "equipped_frame",
    reason: "frame_purchase",
    item: "frame",
    prefix: "frame_",
};
const CURSORS: Kind = Kind {
    tab: "cursors",
    table: "cursor_effects",
    purchases: "user_cursor_effects",
    column: "effect_id",
    selected: "equipped_cursor_effect",
    reason: "cursor_purchase",
    item: "effect",
    prefix: "cursor_",
};

pub fn routes() -> Router<PgPool> {
    Router::new()
        .route("/shop", get(page))
        .route("/api/shop/frames", get(api))
        .route("/api/shop/cursors", get(api))
        .route("/api/shop/frames/purchase", axum::routing::post(api))
        .route("/api/shop/cursors/purchase", axum::routing::post(api))
        .route("/api/shop/frames/equip", axum::routing::post(api))
        .route("/api/shop/cursors/equip", axum::routing::post(api))
}
async fn owner(auth: &Auth, h: &HeaderMap) -> Result<Option<i32>> {
    if let Some(c) = auth.0.as_ref() {
        match c.actor(h).await {
            Ok(a) => return Ok(Some(a.id)),
            Err(Failure(StatusCode::UNAUTHORIZED, _)) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}
impl Kind {
    fn frames(&self) -> bool {
        self.tab == "frames"
    }
    async fn list(&self, pool: &PgPool, uid: Option<i32>) -> Result<Value> {
        let query=format!("SELECT
            coalesce((SELECT jsonb_agg(to_jsonb(i) ORDER BY price,id) FROM {} i WHERE enabled),'[]'::jsonb),
            coalesce((SELECT jsonb_agg({}) FROM {} WHERE user_id=$1),'[]'::jsonb),
            (SELECT to_jsonb(i) FROM {} i JOIN users u ON u.{}=i.id WHERE u.id=$1 AND i.enabled),
            coalesce((SELECT points FROM users WHERE id=$1),0)",self.table,self.column,self.purchases,self.table,self.selected);
        let row = sqlx::query(&query).bind(uid).fetch_one(pool).await?;
        let values = json!([
            row.try_get::<Value, _>(0)?,
            row.try_get::<Value, _>(1)?,
            row.try_get::<Option<Value>, _>(2)?,
            row.try_get::<i32, _>(3)?
        ]);
        let finished = run(
            "api.finish",
            &json!({"op":format!("{}.list",self.tab),"values":values}),
        )?;
        Ok(finished["body"].clone())
    }
    async fn equip(&self, pool: &PgPool, user: i32, id: Option<i32>) -> Result<Value> {
        let sql=format!("UPDATE users SET {}=$2 WHERE id=$1 AND ($2::integer IS NULL OR EXISTS(
            SELECT 1 FROM {} p JOIN {} i ON i.id=p.{} WHERE p.user_id=$1 AND p.{}=$2 AND i.enabled))",
            self.selected,self.purchases,self.table,self.column,self.column);
        let n = sqlx::query(&sql)
            .bind(user)
            .bind(id)
            .execute(pool)
            .await?
            .rows_affected();
        if n != 1 {
            return Err(Failure(
                StatusCode::BAD_REQUEST,
                if self.frames() {
                    "Frame not owned"
                } else {
                    "Cursor effect not owned"
                },
            ));
        }
        Ok(Value::Null)
    }
    async fn purchase(&self, pool: &PgPool, user: i32, id: i32) -> Result<Value> {
        let mut tx = pool.begin().await?;
        let mut balance: i32 =
            sqlx::query_scalar("SELECT points FROM users WHERE id=$1 FOR UPDATE")
                .bind(user)
                .fetch_one(&mut *tx)
                .await?;
        let sql = format!(
            "SELECT to_jsonb(i) FROM {} i WHERE id=$1 AND enabled AND price>=0 FOR SHARE",
            self.table
        );
        let item = sqlx::query_scalar::<_, Value>(&sql)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(Failure(
                StatusCode::BAD_REQUEST,
                if self.frames() {
                    "Frame not found"
                } else {
                    "Cursor effect not found"
                },
            ))?;
        let price =
            i32::try_from(item["price"].as_i64().ok_or_else(missing)?).map_err(|_| missing())?;
        let key = format!("{}{}", self.prefix, field(&item, "key"));
        let sql = format!(
            "INSERT INTO {}(user_id,{}) VALUES($1,$2) ON CONFLICT DO NOTHING",
            self.purchases, self.column
        );
        let acquired = sqlx::query(&sql)
            .bind(user)
            .bind(id)
            .execute(&mut *tx)
            .await?
            .rows_affected()
            == 1;
        // If the receipt survived but the ownership row was lost, restore the
        // ownership without deducting the cost a second time.
        if acquired && !sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM point_transactions WHERE user_id=$1 AND reason=$2 AND ref_slug=$3)")
            .bind(user).bind(self.reason).bind(&key).fetch_one(&mut *tx).await?{
            balance=sqlx::query_scalar("UPDATE users SET points=points-$1 WHERE id=$2 AND points>=$1 RETURNING points")
                .bind(price).bind(user).fetch_optional(&mut *tx).await?.ok_or(Failure(StatusCode::BAD_REQUEST,"Insufficient points"))?;
            sqlx::query("INSERT INTO point_transactions(user_id,amount,reason,ref_slug) VALUES($1,$2,$3,$4)")
                .bind(user).bind(-price).bind(self.reason).bind(key).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(json!({"remainingPoints":balance,(self.item):item}))
    }
}
async fn api(
    State(read): State<PgPool>,
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    uri: axum::http::Uri,
    raw: Body,
) -> Result<Response> {
    let kind = if uri.path().starts_with("/api/shop/frames") {
        &FRAMES
    } else {
        &CURSORS
    };
    let action = match uri.path().rsplit('/').next() {
        Some("purchase") => "buy",
        Some("equip") => "equip",
        _ => "list",
    };
    let op = format!("{}.{action}", kind.tab);
    let uid = owner(&auth, &h).await?;
    if action == "list" {
        return workspace::reply(json!({"status":200,"body":kind.list(&read,uid).await?}));
    }
    let c = auth.config()?;
    c.guard(&h)?;
    let Some(user) = uid else {
        return workspace::reply(run("api.begin", &json!({"op":op}))?);
    };
    if h.get("x-account-id")
        .is_some_and(|v| v != user.to_string().as_str())
    {
        return Err(session::denied());
    }
    let body = workspace::body(raw, 4096).await?;
    let plan = run("api.begin", &json!({"op":op,"actor":user,"body":body}))?;
    if plan["status"].is_number() {
        return workspace::reply(plan);
    }
    let id = plan["context"]
        .as_i64()
        .map(i32::try_from)
        .transpose()
        .map_err(|_| Failure(StatusCode::BAD_REQUEST, "参数错误"))?;
    let result = if action == "equip" {
        kind.equip(&c.db, user, id).await
    } else {
        kind.purchase(&c.db, user, id.ok_or_else(missing)?).await
    };
    let result = match result {
        Ok(v) => run("api.finish", &json!({"op":op,"context":id,"values":[v]}))?,
        Err(Failure(StatusCode::BAD_REQUEST, cause)) => {
            run("api.failure", &json!({"op":op,"cause":cause}))?
        }
        Err(e) => return Err(e),
    };
    workspace::reply(result)
}

async fn page(
    State(read): State<PgPool>,
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
) -> Result<Response> {
    let uid = owner(&auth, &h).await?;
    let (frames, cursors) = tokio::try_join!(FRAMES.list(&read, uid), CURSORS.list(&read, uid))?;
    let content = html! {style{"@keyframes cursor-preview-bob{0%,100%{transform:translateY(0)}50%{transform:translateY(-3px)}}" } div id="shop" data-owner=(uid.unwrap_or(0)){
        (display::catalog(&FRAMES,&frames)?)
        (display::catalog(&CURSORS,&cursors)?)
    }};
    Ok(layout::page("/shop", "积分商城 · MindStack", content)?.into_response())
}
