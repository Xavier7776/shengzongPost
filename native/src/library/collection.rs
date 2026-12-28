use super::*;
pub(super) async fn trash(db: &PgPool, uid: i32) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar("SELECT jsonb_build_object('id',id,'revision',revision,'folder',folder,'title',title,'deleted',date_trunc('milliseconds',deleted_at),'images',(SELECT count(*) FROM study_note_images i WHERE i.user_id=n.user_id AND i.note_id=n.id))
 FROM study_notes n WHERE user_id=$1 AND deleted_at IS NOT NULL ORDER BY deleted_at DESC").bind(uid).fetch_all(db).await?)
}
pub(super) fn plain(n: &Value, body: &mut String) {
    if let Some(s) = n["text"].as_str() {
        body.push_str(s)
    }
    for child in rows(&n["content"]) {
        plain(child, body)
    }
    if matches!(
        field(n, "type"),
        "paragraph" | "hardBreak" | "heading" | "codeBlock"
    ) {
        body.push('\n')
    }
}
fn hit(n: &Value, words: &std::collections::BTreeSet<&str>) -> Option<Value> {
    let mut s = String::new();
    plain(&n["body"], &mut s);
    for item in rows(&n["quiz"]) {
        s.push_str(field(item, "question"));
        s.push('\n');
        s.push_str(field(item, "answer"));
        s.push('\n')
    }
    let title = field(n, "title").to_lowercase();
    let meta = format!(
        "{} {}",
        field(n, "folder"),
        rows(&n["tags"])
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" ")
    )
    .to_lowercase();
    let body = s.to_lowercase();
    let mut rank = 0;
    let mut first = None;
    for &w in words {
        let pos = body.find(w);
        if title.contains(w) {
            rank += 5
        } else if meta.contains(w) {
            rank += 3
        } else {
            pos?;
        }
        if let Some(pos) = pos
            && first.is_none_or(|(i, _)| i > pos)
        {
            first = Some((pos, w))
        }
    }
    let (pos, word) = first.unwrap_or((0, ""));
    let offset = body[..pos].chars().count();
    let start = offset.saturating_sub(24);
    let quote = s
        .chars()
        .skip(offset)
        .take(word.chars().count())
        .collect::<String>();
    let excerpt = s
        .chars()
        .skip(start)
        .take(126)
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    Some(json!({"id":n["id"],"rank":rank,"quote":quote,"excerpt":excerpt}))
}
pub(super) async fn handle(
    Extension(auth): Extension<Auth>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    uri: Uri,
    raw: Body,
) -> Result<Json<Value>> {
    let c = auth.config()?;
    c.guard(&h)?;
    let uid = owner(c, &h, false).await?;
    let b = workspace::body(raw, 3 * 1024 * 1024).await?;
    let target = if uri.path().ends_with("recovery") {
        "recovery"
    } else {
        "library"
    };
    let plan = run(
        "private.request",
        &json!({"target":target,"owner":uid,"body":b}),
    )?;
    let db = &c.db;
    let op = field(&plan, "type");
    match op {
        "denied" => Err(session::denied()),
        "stale" => Err(conflict()),
        "export" | "read" | "write" | "release" | "replace" => {
            backup::handle(c, uid, peer, op, &b).await.map(Json)
        }
        "trash" => Ok(Json(Value::Array(trash(db, uid).await?))),
        "restore" | "purge" => {
            let items = rows(&b["items"]);
            let mut ids = std::collections::HashSet::new();
            for v in items {
                if !ids.insert(field(v, "id").to_ascii_lowercase())
                    || chrono::DateTime::parse_from_rfc3339(field(v, "deleted")).is_err()
                    || v["revision"]
                        .as_u64()
                        .is_none_or(|r| r == 0 || r >= i32::MAX as u64)
                {
                    return Err(conflict());
                }
            }
            let count=sqlx::query_scalar::<_,i64>("WITH locked AS MATERIALIZED (
    SELECT n.id FROM study_notes n JOIN jsonb_to_recordset($2::jsonb) AS i(id uuid,deleted timestamptz,revision int)
      ON n.id=i.id AND n.revision=i.revision AND date_trunc('milliseconds',n.deleted_at)=i.deleted
    WHERE n.user_id=$1 ORDER BY n.id FOR UPDATE OF n
  ), targets AS (SELECT id FROM locked WHERE (SELECT count(*) FROM locked)=$3),
  wiped AS (DELETE FROM study_notes n USING targets t WHERE n.user_id=$1 AND n.id=t.id AND $4::boolean RETURNING n.id),
  recovered AS (UPDATE study_notes n SET deleted_at=NULL,updated_at=now(),revision=n.revision+1 FROM targets t
    WHERE n.id=t.id AND n.user_id=$1 AND NOT $4::boolean RETURNING n.id,n.revision),
  progress AS (UPDATE study_path_progress p SET revision=r.revision FROM recovered r
    WHERE p.user_id=$1 AND p.note_id=r.id AND p.revision=r.revision-1),
  invalidate AS (DELETE FROM study_insights WHERE user_id=$1 AND EXISTS (SELECT 1 FROM targets))
  SELECT (SELECT count(*) FROM wiped)+(SELECT count(*) FROM recovered)").bind(uid).bind(&b["items"]).bind(items.len() as i64).bind(op=="purge").fetch_one(db).await?;
            if count != items.len() as i64 {
                return Err(conflict());
            }
            Ok(Json(
                json!({"entries":storage::entries(db,uid).await?,"trash":trash(db,uid).await?}),
            ))
        }
        "search" | "previews" => {
            let query = field(&b, "query").to_lowercase();
            let words = query.split_whitespace().collect();
            let mut results = Vec::new();
            // Read bounded groups so a large private notebook never materializes in memory.
            let mut last = String::new();
            loop {
                let group:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',n.id,'title',title,'folder',folder,'tags',tags,'body',body,'quiz',quiz) FROM study_live_notes n
 WHERE user_id=$1 AND ($2::text='' OR n.id>nullif($2,'')::uuid)
 AND ($3::jsonb IS NULL OR EXISTS(SELECT 1 FROM jsonb_to_recordset($3) i(id uuid,revision int) WHERE i.id=n.id AND i.revision=n.revision))
 ORDER BY n.id LIMIT 24").bind(uid).bind(&last).bind(if op=="previews"{Some(&b["rows"])}else{None}).fetch_all(db).await?;
                results.extend(group.iter().filter_map(|n| hit(n, &words)));
                if group.len() < 24 {
                    break;
                }
                last = field(&group[23], "id").to_string();
            }
            results.sort_by_key(|v| std::cmp::Reverse(v["rank"].as_u64()));
            Ok(Json(Value::Array(results)))
        }
        _ => Err(invalid()),
    }
}
