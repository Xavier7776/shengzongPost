use super::*;
mod assistant;
mod format;
pub(super) fn validate_analysis(v: &Value) -> Result<Value> {
    format::analysis(v, false)
}
mod insights;
mod provider;
mod review;

pub(crate) async fn assess_quiz(
    c: &Config,
    user: i32,
    peer: SocketAddr,
    input: Value,
) -> Result<Value> {
    provider::Model::new(c, user, peer, "assessment")
        .await?
        .ask("assessment", input)
        .await
}

fn short(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}
fn valid(s: &str, n: usize) -> bool {
    !s.trim().is_empty() && !s.contains('\0') && s.encode_utf16().count() <= n
}
fn number(v: &Value, k: &str) -> Result<i32> {
    v[k].as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .ok_or_else(invalid)
}
fn bad_ai() -> Failure {
    Failure(
        StatusCode::BAD_GATEWAY,
        "模型暂时没有返回可用结果，请重试。",
    )
}
async fn materials(db: &PgPool, user: i32, id: Option<&str>, only: bool) -> Result<Vec<Value>> {
    let mut list=sqlx::query_scalar::<_,Value>("SELECT jsonb_build_object('id',id,'title',title,'folder',folder,'body',body,'quiz',quiz,'revision',revision,'done',EXISTS(SELECT FROM study_path_progress p WHERE p.user_id=n.user_id AND p.note_id=n.id AND p.revision=n.revision),'linked',EXISTS(SELECT 1 FROM study_note_links l WHERE l.user_id=n.user_id AND
 ((l.first_id=$2::text::uuid AND l.second_id=n.id) OR (l.second_id=$2::text::uuid AND l.first_id=n.id)))) FROM study_live_notes n WHERE user_id=$1 AND (NOT $3 OR id=$2::text::uuid) ORDER BY updated_at DESC,id").bind(user).bind(id).bind(only).fetch_all(db).await?;
    for n in &mut list {
        let mut s = String::new();
        collection::plain(&n["body"].take(), &mut s);
        n["text"] = json!(s.trim());
    }
    if id.is_some_and(|key| !list.iter().any(|x| x["id"] == key)) {
        return Err(missing());
    }
    Ok(list)
}
async fn conversation(db: &PgPool, user: i32, id: &str, before: i32) -> Result<Option<Value>> {
    Ok(sqlx::query_scalar("SELECT to_jsonb(r) FROM (SELECT id,title,scope,anchor,turns,updated_at AS updated,
 COALESCE((SELECT jsonb_agg(m ORDER BY seq DESC) FROM (
 SELECT seq,question,answer,sources,created_at AS created FROM study_note_messages
 WHERE user_id=t.user_id AND thread_id=t.id AND seq<$3 ORDER BY seq DESC LIMIT 20) m),'[]') AS messages
 FROM study_live_threads t WHERE user_id=$1 AND id=$2::text::uuid) r").bind(user).bind(id).bind(before).fetch_optional(db).await?)
}
pub(super) async fn overview(db: &PgPool, user: i32) -> Result<Value> {
    insights::overview(db, user).await
}
pub(super) async fn edges(db: &PgPool, user: i32) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar("SELECT jsonb_build_object('a',first_id,'b',second_id) FROM study_note_links l WHERE user_id=$1
 AND EXISTS(SELECT FROM study_live_notes n WHERE n.user_id=l.user_id AND n.id=l.first_id)
 AND EXISTS(SELECT FROM study_live_notes n WHERE n.user_id=l.user_id AND n.id=l.second_id)").bind(user).fetch_all(db).await?)
}
pub(super) async fn read(
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    Query(q): Params,
) -> Result<Json<Value>> {
    let c = auth.config()?;
    let user = owner(c, &h, false).await?;
    let db = &c.db;
    let id = q.get("id").map(String::as_str);
    if id.is_some()
        && run("private.read", &json!({"target":"notes","query":{"id":id}}))?["type"] != "note"
    {
        return Err(invalid());
    }
    let param = |k: &str, default: i32| {
        q.get(k)
            .map_or(Ok(default), |s| s.parse::<i32>().map_err(|_| invalid()))
    };
    Ok(Json(match q.get("type").map(String::as_str) {
        Some("graph") => json!(edges(db, user).await?),
        Some("threads") => {
            let search = q.get("q").map_or("", |s| s.trim());
            let offset = param("offset", 0)?;
            if search.encode_utf16().count() > 100 || search.contains('\0') || offset < 0 {
                return Err(invalid());
            }
            json!(sqlx::query_scalar::<_,Value>("SELECT to_jsonb(r) FROM (SELECT id,title,scope,anchor,turns,updated_at AS updated FROM study_live_threads t
 WHERE t.user_id=$1 AND ($2='' OR EXISTS(SELECT FROM study_note_messages m WHERE m.user_id=t.user_id AND m.thread_id=t.id
 AND strpos(lower(m.question || ' ' || m.answer),lower($2))>0)) ORDER BY updated_at DESC,id LIMIT 21 OFFSET $3) r").bind(user).bind(search).bind(offset).fetch_all(db).await?)
        }
        Some("thread") => {
            let before = param("before", i32::MAX)?;
            if before < 1 {
                return Err(invalid());
            }
            conversation(db, user, id.ok_or_else(invalid)?, before)
                .await?
                .ok_or_else(missing)?
        }
        Some("deck") => {
            review::deck(db, user, id, q.get("extra").is_some_and(|s| s == "1")).await?
        }
        Some("links") => assistant::connections(
            &materials(db, user, id, false).await?,
            id.ok_or_else(invalid)?,
        )?,
        _ => return Err(invalid()),
    }))
}
async fn link(db: &PgPool, user: i32, b: &Value) -> Result<()> {
    let mut ids = [
        field(b, "id").to_lowercase(),
        field(b, "other").to_lowercase(),
    ];
    ids.sort();
    if ids[0] == ids[1] {
        return Err(invalid());
    }
    let enabled = b["enabled"] == true;
    let sql = if enabled {
        "INSERT INTO study_note_links(user_id,first_id,second_id) SELECT a.user_id,a.id,b.id FROM study_live_notes a JOIN study_live_notes b ON a.user_id=b.user_id WHERE a.user_id=$1 AND a.id=$2::text::uuid AND b.id=$3::text::uuid ON CONFLICT(user_id,first_id,second_id) DO UPDATE SET first_id=EXCLUDED.first_id"
    } else {
        "DELETE FROM study_note_links WHERE user_id=$1 AND first_id=$2::text::uuid AND second_id=$3::text::uuid"
    };
    if sqlx::query(sql)
        .bind(user)
        .bind(&ids[0])
        .bind(&ids[1])
        .execute(db)
        .await?
        .rows_affected()
        == 0
        && enabled
    {
        return Err(missing());
    }
    Ok(())
}
pub(super) async fn write(
    Extension(auth): Extension<Auth>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    uri: Uri,
    h: HeaderMap,
    raw: Body,
) -> Result<Json<Value>> {
    let c = auth.config()?;
    c.guard(&h)?;
    let (target, max) = match uri.path() {
        "/api/admin/questions/format" => ("question", 192 * 1024),
        "/api/admin/study-plan/ai" => ("plan", 512 * 1024),
        "/api/admin/notes/format" => ("format", 100000),
        "/api/admin/notes/analyze" => ("analyze", 24000),
        "/api/admin/notes/insights" => ("insights", 2048),
        _ => ("learning", 16000),
    };
    let staff = matches!(target, "question" | "plan");
    let user = owner(c, &h, staff).await?;
    let b = workspace::body(raw, max).await?;
    let command = if staff {
        json!(target)
    } else {
        run(
            "learning.command",
            &json!({"target":target,"owner":user,"body":b,"limit":16000}),
        )?
    };
    let op = command.as_str().ok_or_else(invalid)?;
    let db = &c.db;
    match op {
        "denied" => return Err(session::denied()),
        "invalid" => return Err(invalid()),
        "link" => link(db, user, &b).await?,
        "settings" => review::settings(db, user, &b["settings"]).await?,
        "grade" => review::grade(db, user, &b).await?,
        "removeThread" => {
            if sqlx::query("DELETE FROM study_note_threads WHERE user_id=$1 AND id=$2::text::uuid AND turns=$3").bind(user).bind(field(&b,"id")).bind(number(&b,"turns")?).execute(db).await?.rows_affected()==0{return Err(conflict())}
        }
        "step" | "read" | "generate" | "refresh" => {
            return insights::handle(c, user, op, &b, peer).await.map(Json);
        }
        _ => {
            let ai = provider::Model::new(c, user, peer, target).await?;
            return Ok(Json(match op {
                "ask" | "suggest" | "quiz" => assistant::handle(db, user, op, &b, &ai).await?,

                _ => format::handle(db, user, op, &b, &ai).await?,
            }));
        }
    }
    Ok(Json(json!({"ok":true})))
}
