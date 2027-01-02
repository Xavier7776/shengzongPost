use super::*;

pub(super) async fn entries(db: &PgPool, uid: i32) -> Result<Vec<Value>> {
    entries_for_list(db, uid, None).await
}

// Only the management page needs covers and snippets. Avoid per-row correlated
// subqueries by aggregating covers once and skipping body extraction elsewhere.
pub(super) async fn entries_for_list(
    db: &PgPool,
    uid: i32,
    folder: Option<&str>,
) -> Result<Vec<Value>> {
    let Some(folder) = folder else {
        return Ok(sqlx::query_scalar(
            "SELECT jsonb_build_object('id',id,'title',title,'folder',folder,\
             'tags',tags,'revision',revision,'updated',updated_at) \
             FROM study_live_notes WHERE user_id=$1 ORDER BY updated_at DESC,id",
        )
        .bind(uid)
        .fetch_all(db)
        .await?);
    };
    Ok(sqlx::query_scalar(
        r#"WITH covers AS (
            SELECT DISTINCT ON (note_id) note_id, id
            FROM study_note_images
            WHERE user_id=$1 AND removed_at IS NULL
            ORDER BY note_id, created_at, id
        )
        SELECT jsonb_build_object('id',n.id,'title',n.title,'folder',n.folder,
            'tags',n.tags,'revision',n.revision,'updated',n.updated_at,'cover',c.id)
        || CASE WHEN ($2 = '' OR n.folder=$2)
           THEN jsonb_build_object('preview',(
             SELECT left(string_agg(fragment,' '),220)
             FROM (SELECT left(value #>> '{}',220) AS fragment
                   FROM jsonb_path_query(n.body,'strict $.** ? (@.type == "text").text','{}',true) AS parts(value)
                   LIMIT 40) pieces
           )) ELSE '{}'::jsonb END
        FROM study_live_notes n
        LEFT JOIN covers c ON c.note_id=n.id
        WHERE n.user_id=$1
        ORDER BY n.updated_at DESC,n.id"#,
    )
    .bind(uid)
    .bind(folder)
    .fetch_all(db)
    .await?)
}
pub(super) async fn note(db: &PgPool, uid: i32, id: &str) -> Result<Value> {
    sqlx::query_scalar("SELECT jsonb_build_object('id',id,'title',title,'folder',folder,'body',body,'quiz',quiz,'revision',revision,'updated',updated_at,
 'images',ARRAY(SELECT i.id FROM study_note_images i WHERE i.user_id=n.user_id AND i.note_id=n.id AND i.removed_at IS NULL ORDER BY i.created_at,i.id))
 FROM study_live_notes n WHERE user_id=$1 AND id=$2::text::uuid").bind(uid).bind(id).fetch_optional(db).await?.ok_or_else(missing)
}
pub(super) async fn change(
    db: &PgPool,
    uid: i32,
    id: &str,
    rev: i32,
    op: &str,
    b: &Value,
) -> Result<Value> {
    let d = &b["draft"];
    let image_id = field(b, "imageId");
    if op == "save" && rev == 0 && uid > 0 {
        sqlx::query(
            "INSERT INTO study_note_spaces(id,account_id) VALUES($1,$1) ON CONFLICT DO NOTHING",
        )
        .bind(uid)
        .execute(db)
        .await?;
    }
    let result=match op{
 "save"=>{
 let mut q=sqlx::query_scalar(if rev==0{
 "INSERT INTO study_notes(user_id,id,title,folder,body,quiz) VALUES($1,$2::text::uuid,$3,$4,$5,$6)
 ON CONFLICT DO NOTHING RETURNING jsonb_build_object('revision',revision,'updated',updated_at)"
 }else{
 "UPDATE study_notes SET title=$3,folder=$4,body=$5,quiz=$6,updated_at=now(),revision=revision+1 WHERE user_id=$1 AND id=$2::text::uuid AND revision=$7 AND deleted_at IS NULL
 RETURNING jsonb_build_object('revision',revision,'updated',updated_at)"
 }).bind(uid).bind(id).bind(field(d,"title")).bind(field(d,"folder")).bind(&d["body"]).bind(&d["quiz"]);
 if rev>0{q=q.bind(rev)}q.fetch_optional(db).await?
 }
 "delete"=>sqlx::query_scalar("UPDATE study_notes SET deleted_at=now() WHERE user_id=$1 AND id=$2::text::uuid AND revision=$3 AND deleted_at IS NULL RETURNING jsonb_build_object('ok',true)").bind(uid).bind(id).bind(rev).fetch_optional(db).await?,
 "attach"=>{
 let data=field(b,"image");
 let hash=fingerprint(data).await?;
 if let Some(dup)=sqlx::query_scalar::<_,Value>("SELECT jsonb_build_object('id',n.id,'imageId',i.id,'title',n.title,'hidden',i.removed_at IS NOT NULL OR n.deleted_at IS NOT NULL)
 FROM study_note_images i JOIN study_notes n ON n.user_id=i.user_id AND n.id=i.note_id
 WHERE i.user_id=$1 AND (i.fingerprint=$2 OR (i.fingerprint IS NULL AND i.image=$3)) LIMIT 1")
 .bind(uid).bind(&hash).bind(data).fetch_optional(db).await?{
 if dup["hidden"]==true{return Err(Failure(StatusCode::CONFLICT,"这张截图已移除，请先恢复原笔记或版本。"))}
 return Ok(json!({"duplicate":dup}))
 }
 sqlx::query_scalar("INSERT INTO study_note_images(user_id,note_id,id,image,fingerprint) SELECT user_id,id,$3::text::uuid,$4,$5 FROM study_live_notes WHERE user_id=$1 AND id=$2::text::uuid ON CONFLICT DO NOTHING RETURNING jsonb_build_object('ok',true)").bind(uid).bind(id).bind(image_id).bind(data).bind(hash).fetch_optional(db).await?
 }
 "detach"=>sqlx::query_scalar("WITH prior AS (
    SELECT * FROM study_live_notes WHERE user_id=$1 AND id=$2::text::uuid AND revision=$3 FOR UPDATE
  ), hidden AS (
    UPDATE study_note_images i SET removed_at=now() FROM prior p
    WHERE i.user_id=p.user_id AND i.note_id=p.id AND i.id=$4::text::uuid AND removed_at IS NULL RETURNING p.id
  ), saved AS (
    INSERT INTO study_note_versions(user_id,note_id,revision,title,folder,body,quiz,tags,image_ids,created_at)
    SELECT p.user_id,p.id,p.revision,p.title,p.folder,p.body,p.quiz,p.tags,
      ARRAY(SELECT id FROM study_note_images WHERE user_id=p.user_id AND note_id=p.id AND removed_at IS NULL),p.updated_at
    FROM prior p JOIN hidden h ON h.id=p.id
  ), trimmed AS (
    DELETE FROM study_note_versions v WHERE v.user_id=$1 AND v.note_id=$2::text::uuid AND EXISTS (SELECT 1 FROM hidden)
      AND v.revision IN (SELECT revision FROM study_note_versions WHERE user_id=$1 AND note_id=$2::text::uuid ORDER BY revision DESC OFFSET 29)
  ) UPDATE study_notes n SET revision=n.revision+1,updated_at=now() FROM hidden h
    WHERE n.user_id=$1 AND n.id=h.id RETURNING jsonb_build_object('revision',n.revision,'updated',n.updated_at)").bind(uid).bind(id).bind(rev).bind(image_id).fetch_optional(db).await?,
 _=>return Err(invalid())
 };
    result.ok_or_else(conflict)
}
pub(super) async fn question(
    db: &PgPool,
    uid: i32,
    id: &str,
    rev: i32,
    op: &str,
    b: &Value,
    d: &Value,
) -> Result<Value> {
    let next:Option<i32>=match op{
 "save"=>{
 for side in ["q","a"]{ for url in rows(&d["images"][side]){fingerprint(url.as_str().ok_or_else(invalid)?).await?;}}
 let insert="WITH added AS (
 INSERT INTO private_questions(user_id,id,q,a,c,project,fav,archived,images,mistakes)
 SELECT $1,$2::text::uuid,$3,$4,$5,$6,$7,$8,$9,$10
 WHERE $11::text IS NULL OR EXISTS(SELECT 1 FROM study_live_notes WHERE user_id=$1 AND id=$11::text::uuid FOR UPDATE)
 ON CONFLICT DO NOTHING RETURNING user_id,id,revision
 ), linked AS (INSERT INTO study_question_notes(user_id,question_id,note_id)
 SELECT user_id,id,$11::text::uuid FROM added WHERE $11::text IS NOT NULL)
 SELECT revision FROM added";
 let update="UPDATE private_questions SET q=$3,a=$4,c=$5,project=$6,fav=$7,archived=$8,images=$9,revision=revision+1 WHERE user_id=$1 AND id=$2::text::uuid AND revision=$10 RETURNING revision";
 let q=sqlx::query_scalar(if rev==0{insert}else{update}).bind(uid).bind(id).bind(field(d,"q")).bind(field(d,"a")).bind(field(d,"c")).bind(field(d,"project")).bind(d["fav"].as_bool()).bind(d["archived"].as_bool()).bind(&d["images"]);
 if rev==0{q.bind(d["mistakes"].as_i64().unwrap_or(0) as i32).bind(b["noteId"].as_str())}else{q.bind(rev)}.fetch_optional(db).await?
 }
 "delete"=>sqlx::query_scalar("DELETE FROM private_questions WHERE user_id=$1 AND id=$2::text::uuid AND revision=$3 RETURNING revision").bind(uid).bind(id).bind(rev).fetch_optional(db).await?,
 "mark"=>sqlx::query_scalar("UPDATE private_questions SET fav=$4,archived=$5,revision=revision+1 WHERE user_id=$1 AND id=$2::text::uuid AND revision=$3 RETURNING revision").bind(uid).bind(id).bind(rev).bind(b["fav"].as_bool()).bind(b["archived"].as_bool()).fetch_optional(db).await?,
 "mistake"|"mastered"=>sqlx::query_scalar("WITH changed AS (
 UPDATE private_questions SET mistakes=CASE WHEN $4 THEN 0 ELSE LEAST(2147483646,mistakes)+1 END,revision=revision+1 WHERE user_id=$1 AND id=$2::text::uuid AND revision=$3 AND NOT archived RETURNING revision,project
 ), recorded AS (
 INSERT INTO study_practice_events(user_id,event_id,study_date,attempts,correct)
 SELECT $1,gen_random_uuid()::text,(now() AT TIME ZONE 'Asia/Shanghai')::date,1,CASE WHEN $4 THEN 1 ELSE 0 END FROM changed WHERE $5 AND project<>'实验结果对比'
 ) SELECT revision FROM changed").bind(uid).bind(id).bind(rev).bind(op=="mastered").bind(b["recordPractice"]==true).fetch_optional(db).await?,
 _=>return Err(invalid())
 };
    Ok(json!({"revision":next.ok_or_else(conflict)?}))
}
