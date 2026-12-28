use super::*;

pub(super) async fn detail(
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    Param(id): Param<i32>,
) -> Result<Json<Value>> {
    let c = gate(&auth, &h, false).await?;
    sqlx::query_scalar("SELECT to_jsonb(r) FROM post_edit_requests r WHERE id=$1")
        .bind(id)
        .fetch_optional(&c.db)
        .await?
        .map(Json)
        .ok_or_else(missing)
}
pub(super) async fn decision(
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    uri: Uri,
    method: Method,
    Param(id): Param<i32>,
    raw: Body,
) -> Result<Response> {
    let c = gate(&auth, &h, true).await?;
    let op = if method == Method::DELETE {
        "comment.delete"
    } else if uri.path().starts_with("/api/comments/") {
        "comment.review"
    } else {
        "edit.review"
    };
    let b = if method == Method::DELETE {
        Value::Null
    } else {
        workspace::body(raw, 65536).await?
    };
    let plan = run(
        "api.begin",
        &json!({"op":op,"params":{"id":id},"admin":true,"body":b}),
    )?;
    if plan.get("status").is_some() {
        return workspace::reply(plan);
    }
    let args = &plan["calls"][0][1];
    let mut tx = c.db.begin().await?;
    let result = match op {
        "comment.delete" => {
            sqlx::query("DELETE FROM comments WHERE id=$1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            Value::Null
        }
        "comment.review" => {
            sqlx::query("SELECT id FROM users WHERE id=(SELECT user_id FROM comments WHERE id=$1) FOR UPDATE").bind(id).execute(&mut *tx).await?;
            sqlx::query_scalar("WITH previous AS (SELECT status FROM comments WHERE id=$1),
      changed AS (UPDATE comments SET status=$2 WHERE id=$1 RETURNING *),
      reward AS (UPDATE users SET points=points+5 WHERE id IN (
        SELECT changed.user_id FROM changed,previous WHERE changed.status='approved' AND previous.status<>'approved'
          AND EXISTS(SELECT 1 FROM posts WHERE slug=changed.post_slug AND published=true)
          AND NOT EXISTS(SELECT 1 FROM point_transactions WHERE user_id=changed.user_id AND reason='comment_approved' AND ref_slug=changed.post_slug)
      ) RETURNING id),
      audit AS (INSERT INTO point_transactions(user_id,amount,reason,ref_slug)
        SELECT reward.id,5,'comment_approved',changed.post_slug FROM reward,changed RETURNING id)
      SELECT to_jsonb(changed) FROM changed").bind(id).bind(args[1].as_str()).fetch_optional(&mut *tx).await?.ok_or_else(missing)?
        }
        _ => {
            let current: Value = sqlx::query_scalar(
                "SELECT to_jsonb(r) FROM post_edit_requests r WHERE id=$1 FOR UPDATE",
            )
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(missing)?;
            if current["status"] != "pending" {
                return Err(conflict());
            }
            let mut post = Value::Null;
            if args[1] == "approved" {
                let slug = field(&current, "post_slug");
                let content = clean(field(&current, "content"));
                let q = if let Some(s) = slug.strip_prefix("__new__:") {
                    sqlx::query_scalar("INSERT INTO posts(slug,title,excerpt,content,tags,published,cover_image,attachments,author_id)
 SELECT $3,title,coalesce(excerpt,''),$2,tags,false,cover_image,'[]'::jsonb,user_id FROM post_edit_requests WHERE id=$1
 RETURNING jsonb_build_object('slug',slug,'published',published)").bind(id).bind(&content).bind(if s.is_empty(){"untitled"}else{s})
                } else {
                    sqlx::query_scalar("UPDATE posts p SET title=r.title,excerpt=r.excerpt,content=$2,tags=r.tags,cover_image=coalesce(r.cover_image,p.cover_image),updated_at=now()
 FROM post_edit_requests r WHERE r.id=$1 AND p.slug=r.post_slug AND p.author_id=r.user_id AND p.published
 AND NOT EXISTS(SELECT 1 FROM learn_editions l WHERE l.post_id=p.id AND (p.title,p.excerpt,p.content,p.tags) IS DISTINCT FROM (r.title,r.excerpt,$2,r.tags))
 RETURNING jsonb_build_object('slug',p.slug,'published',p.published)").bind(id).bind(&content)
                };
                post = q
                    .fetch_optional(&mut *tx)
                    .await
                    .map_err(db_error)?
                    .ok_or_else(conflict)?;
            }
            let request:Value=sqlx::query_scalar("UPDATE post_edit_requests SET status=$2,admin_note=$3,reviewed_at=now() WHERE id=$1 RETURNING to_jsonb(post_edit_requests)").bind(id).bind(args[1].as_str()).bind(args[2].as_str()).fetch_one(&mut *tx).await?;
            json!({"request":request,"post":post})
        }
    };
    tx.commit().await?;
    if plan["passthrough"] == true {
        return Ok(Json(result).into_response());
    }
    workspace::reply(run("api.finish", &json!({"op":op,"values":[result]}))?)
}
