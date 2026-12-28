use super::*;
mod merge;
fn positive(b: &Value, key: &str) -> Result<i32> {
    b[key]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .filter(|n| *n > 0)
        .ok_or_else(invalid)
}
pub(super) async fn read(
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    Query(q): Params,
) -> Result<Response> {
    let c = auth.config()?;
    let uid = owner(c, &h, false).await?;
    if h.get("x-account-id")
        .is_some_and(|x| x != uid.to_string().as_str())
    {
        return Err(session::denied());
    }
    let db = &c.db;
    let validate = |id: &str| -> Result<()> {
        if run("private.read", &json!({"target":"notes","query":{"id":id}}))?["type"] != "note" {
            return Err(invalid());
        }
        Ok(())
    };
    if let Some(id) = q.get("history") {
        validate(id)?;
        let versions=sqlx::query_scalar::<_,Value>("SELECT jsonb_build_object('title',title,'folder',folder,'body',body,'quiz',quiz,'tags',tags,'images',image_ids,'revision',revision,'created',created_at)
 FROM study_note_versions v WHERE user_id=$1 AND note_id=$2::text::uuid
 AND EXISTS(SELECT 1 FROM study_live_notes n WHERE n.user_id=v.user_id AND n.id=v.note_id)
 ORDER BY revision DESC LIMIT 30").bind(uid).bind(id).fetch_all(db).await?;
        if !q.contains_key("includeRemoved") {
            return Ok(Json(versions).into_response());
        }
        let removed=sqlx::query_scalar::<_,i64>("SELECT count(*) FROM study_note_images i JOIN study_live_notes n ON n.user_id=i.user_id AND n.id=i.note_id WHERE i.user_id=$1 AND i.note_id=$2::text::uuid AND i.removed_at IS NOT NULL").bind(uid).bind(id).fetch_one(db).await?;
        return Ok(Json(json!({"versions":versions,"removed":removed})).into_response());
    }
    if let Some(id) = q.get("imageId") {
        validate(id)?;
        let image = sqlx::query_scalar::<_, String>(
            "SELECT image FROM study_note_inbox WHERE user_id=$1 AND id=$2::text::uuid",
        )
        .bind(uid)
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or_else(missing)?;
        let (mime, data) = image_bytes(&image)?;
        return Ok(([(header::CONTENT_TYPE, mime)], data).into_response());
    }
    let list=sqlx::query_scalar::<_,Value>("SELECT jsonb_build_object('id',id,'plan',plan) FROM study_note_inbox WHERE user_id=$1 ORDER BY created_at").bind(uid).fetch_all(db).await?;
    Ok(Json(list).into_response())
}
async fn restore(db: &PgPool, uid: i32, b: &Value, images: bool) -> Result<Value> {
    let rev = positive(b, "revision")?;
    let id = field(b, "target");
    let result = if images {
        sqlx::query_scalar("WITH changed AS (
 UPDATE study_notes n SET revision=n.revision+1,updated_at=now()
 WHERE n.user_id=$1 AND n.id=$2::text::uuid AND n.revision=$3 AND n.deleted_at IS NULL
 AND EXISTS(SELECT 1 FROM study_note_images i WHERE i.user_id=n.user_id AND i.note_id=n.id AND i.removed_at IS NOT NULL)
 RETURNING n.user_id,n.id,n.revision,n.updated_at,n.tags
 ), recovered AS (
 UPDATE study_note_images i SET removed_at=NULL FROM changed c WHERE i.user_id=c.user_id AND i.note_id=c.id AND i.removed_at IS NOT NULL
 ) SELECT jsonb_build_object('revision',revision,'updated',updated_at,'tags',tags) FROM changed")
 .bind(uid).bind(id).bind(rev).fetch_optional(db).await?
    } else {
        // The existing study_snapshot trigger records the current document and images before replacement.
        sqlx::query_scalar("WITH changed AS (
 UPDATE study_notes n SET title=v.title,folder=v.folder,body=v.body,quiz=v.quiz,tags=coalesce(v.tags,n.tags),revision=n.revision+1,updated_at=now()
 FROM study_note_versions v WHERE n.user_id=$1 AND n.id=$2::text::uuid AND n.revision=$3 AND n.deleted_at IS NULL
 AND v.user_id=n.user_id AND v.note_id=n.id AND v.revision=$4
 RETURNING n.id,n.revision,n.updated_at,n.tags,v.image_ids
 ), recovered AS (
 UPDATE study_note_images i SET removed_at=NULL FROM changed c WHERE i.user_id=$1 AND i.note_id=c.id AND i.id=ANY(c.image_ids) AND i.removed_at IS NOT NULL
 ) SELECT jsonb_build_object('revision',revision,'updated',updated_at,'tags',tags) FROM changed")
 .bind(uid).bind(id).bind(rev).bind(positive(b,"version")?).fetch_optional(db).await?
    };
    result.ok_or_else(conflict)
}
pub(super) async fn write(
    Extension(auth): Extension<Auth>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    raw: Body,
) -> Result<Json<Value>> {
    let c = auth.config()?;
    c.guard(&h)?;
    let uid = owner(c, &h, false).await?;
    let mut b = workspace::body(raw, 4 * 1024 * 1024).await?;
    let image = b
        .as_object_mut()
        .ok_or_else(invalid)?
        .remove("image")
        .unwrap_or_default();
    let command = run(
        "learning.command",
        &json!({"target":"inbox","owner":uid,"body":b}),
    )?;
    let db = &c.db;
    let image_id = field(&b, "imageId");
    let result = match command.as_str().unwrap_or_default() {
        "denied" => return Err(session::denied()),
        "restore" | "restoreImages" => restore(db, uid, &b, command == "restoreImages").await?,
        "discard" => {
            sqlx::query("DELETE FROM study_note_inbox WHERE user_id=$1 AND id=$2::text::uuid")
                .bind(uid)
                .bind(image_id)
                .execute(db)
                .await?;
            json!({"ok":true})
        }
        "stage" => {
            likes::attempts(
                db,
                &c.throttle,
                "upload",
                &uid.to_string(),
                &peer.ip().to_string(),
                30,
                60,
                3600,
            )
            .await?;
            let data = image.as_str().ok_or_else(invalid)?;
            let hash = fingerprint(data).await?;
            if let Some(dup)=sqlx::query_scalar::<_,Value>("SELECT jsonb_build_object('id',n.id,'title',n.title,'trashed',n.deleted_at,'hidden',i.removed_at)
 FROM study_note_images i JOIN study_notes n ON n.user_id=i.user_id AND n.id=i.note_id
 WHERE i.user_id=$1 AND (i.fingerprint=$2 OR (i.fingerprint IS NULL AND i.image=$3)) LIMIT 1").bind(uid).bind(&hash).bind(data).fetch_optional(db).await?{
 if !dup["trashed"].is_null(){return Err(Failure(StatusCode::CONFLICT,"请先从回收站恢复原笔记。"))}
 if !dup["hidden"].is_null(){return Err(Failure(StatusCode::CONFLICT,"请先在历史版本中恢复原图。"))}
 return Ok(Json(json!({"duplicate":dup})))
 }
            if uid > 0 {
                sqlx::query("INSERT INTO study_note_spaces(id,account_id) VALUES($1,$1) ON CONFLICT DO NOTHING").bind(uid).execute(db).await?;
            }
            let pending=sqlx::query_scalar::<_,Value>("INSERT INTO study_note_inbox(user_id,id,image,fingerprint) VALUES($1,$2::text::uuid,$3,$4) ON CONFLICT(user_id,fingerprint) DO UPDATE SET fingerprint=excluded.fingerprint RETURNING jsonb_build_object('id',id,'plan',plan)").bind(uid).bind(image_id).bind(data).bind(hash).fetch_one(db).await?;
            json!({"pending":pending})
        }
        "keep" | "apply" => file(db, uid, &b, command == "apply").await?,
        _ => return Err(invalid()),
    };
    Ok(Json(result))
}
async fn file(db: &PgPool, uid: i32, b: &Value, apply: bool) -> Result<Value> {
    let img = field(b, "imageId");
    let mut draft = if let Some(id) = b["target"].as_str() {
        storage::note(db, uid, id).await.map_err(|e| {
            if e.0 == StatusCode::NOT_FOUND {
                conflict()
            } else {
                e
            }
        })?
    } else {
        json!({"revision":0,"images":[],"title":"","folder":b["folder"].as_str().unwrap_or_default(),"body":{"type":"doc","content":[{"type":"paragraph"}]},"quiz":[]})
    };
    let rev = draft["revision"].as_i64().unwrap_or_default() as i32;
    let mut tx = db.begin().await?;
    let plan=sqlx::query_scalar::<_,Value>("SELECT coalesce(plan,'null'::jsonb) FROM study_note_inbox WHERE user_id=$1 AND id=$2::text::uuid FOR UPDATE").bind(uid).bind(img).fetch_optional(&mut *tx).await?.ok_or_else(conflict)?;
    if apply {
        if plan.is_null()
            || b["manual"] != true
                && (b["target"] != plan["target"]
                    || plan["revision"] != rev
                    || !matches!(field(&plan, "action"), "merge" | "new"))
        {
            return Err(conflict());
        }
        merge::apply(&mut draft, &plan["analysis"], img)?;
    } else if b["revision"] != rev {
        return Err(conflict());
    }
    if run("note.draft", &draft)? != true || draft.to_string().encode_utf16().count() > 600000 {
        return Err(invalid());
    }
    let id = match b["target"].as_str() {
        Some(s) => s.to_owned(),
        None => {
            sqlx::query_scalar::<_, String>("SELECT gen_random_uuid()::text")
                .fetch_one(&mut *tx)
                .await?
        }
    };
    let mut q=sqlx::query_scalar::<_,Value>(if rev==0{
 "INSERT INTO study_notes(user_id,id,title,folder,body,quiz) VALUES($1,$2::text::uuid,$3,$4,$5,$6) RETURNING jsonb_build_object('revision',revision,'updated',updated_at)"
 }else{
 "UPDATE study_notes SET title=$3,folder=$4,body=$5,quiz=$6,revision=revision+1,updated_at=now() WHERE user_id=$1 AND id=$2::text::uuid AND revision=$7 AND deleted_at IS NULL RETURNING jsonb_build_object('revision',revision,'updated',updated_at)"
 }).bind(uid).bind(&id).bind(field(&draft,"title")).bind(field(&draft,"folder")).bind(&draft["body"]).bind(&draft["quiz"]);
    if rev > 0 {
        q = q.bind(rev)
    }
    let saved = q.fetch_optional(&mut *tx).await?.ok_or_else(conflict)?;
    let moved=sqlx::query("WITH source AS (DELETE FROM study_note_inbox WHERE user_id=$1 AND id=$2::text::uuid RETURNING *) INSERT INTO study_note_images(user_id,note_id,id,image,fingerprint) SELECT user_id,$3::text::uuid,id,image,fingerprint FROM source ON CONFLICT DO NOTHING").bind(uid).bind(img).bind(&id).execute(&mut *tx).await?;
    if moved.rows_affected() != 1 {
        return Err(conflict());
    }
    draft["id"] = id.into();
    draft["revision"] = saved["revision"].clone();
    draft["images"]
        .as_array_mut()
        .ok_or_else(invalid)?
        .push(img.into());
    tx.commit().await?;
    Ok(
        json!({"entry":{"id":draft["id"],"folder":draft["folder"],"title":draft["title"],"updated":saved["updated"]},"note":draft}),
    )
}
