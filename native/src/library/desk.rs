use super::*;
fn delta(items: &[Value], known: &Value) -> Value {
    let mut order = vec![];
    let mut changes = vec![];
    for item in items {
        let id = field(item, "id");
        order.push(id);
        if item["revision"] != known[id] {
            changes.push(item)
        }
    }
    json!({"order":order,"changes":changes})
}
async fn questions(db: &PgPool, uid: i32, ids: Option<&Value>) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar("SELECT jsonb_build_object('id',q.id,'q',q.q,'a',q.a,'c',q.c,'project',q.project,'fav',q.fav,'archived',q.archived,'mistakes',q.mistakes,'revision',q.revision,
 'createdDay',to_char(q.created_at AT TIME ZONE 'Asia/Shanghai','YYYY-MM-DD'),'qCount',jsonb_array_length(q.images->'q'),'aCount',jsonb_array_length(q.images->'a'))
 FROM private_questions q WHERE q.user_id=$1 AND q.project<>'实验结果对比'
 AND ($2::jsonb IS NULL OR q.id IN (SELECT value::uuid FROM jsonb_array_elements_text($2)) AND EXISTS
 (SELECT 1 FROM study_question_notes l JOIN study_live_notes n ON n.user_id=l.user_id AND n.id=l.note_id WHERE q.user_id=l.user_id AND q.id=l.question_id))
 ORDER BY q.created_at DESC,q.id").bind(uid).bind(ids).fetch_all(db).await?)
}
pub(super) async fn read(
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    raw: Body,
) -> Result<Json<Value>> {
    let c = auth.config()?;
    c.guard(&h)?;
    let uid = admin(c, &h).await?;
    let command = run("desk.read", &workspace::body(raw, 1024 * 1024).await?)?;
    if command.is_null() {
        return Err(invalid());
    }
    if command["owner"] != uid {
        return Err(session::denied());
    }
    let db = &c.db;
    let known = &command["versions"];
    let rev = &command["revision"];
    let result = match field(&command, "view") {
        "bank" => delta(&questions(db, uid, None).await?, known),
        "note" => {
            let id = field(&command, "note");
            let note = match storage::note(db, uid, id).await {
                Ok(v) => v,
                Err(Failure(StatusCode::NOT_FOUND, _)) => Value::Null,
                Err(e) => return Err(e),
            };
            let current = &note["revision"];
            json!({"revision":current,"note":if current==rev{&Value::Null}else{&note}})
        }
        "home" => {
            let (records, plan) =
                tokio::try_join!(workspace::records(db, uid), workspace::load(db, uid))?;
            let mut data = json!({"records":delta(rows(&records),known)});
            if plan["revision"] != *rev {
                data["plan"] = plan
            }
            data
        }
        _ => return Err(invalid()),
    };
    Ok(Json(json!({"owner":uid,"data":result})))
}
async fn today(db: &PgPool, uid: i32) -> Result<Value> {
    Ok(sqlx::query_scalar("SELECT jsonb_build_object('day',(now() AT TIME ZONE 'Asia/Shanghai')::date,'count',coalesce(sum(attempts),0),'correct',coalesce(sum(correct),0),
 'links',coalesce((SELECT jsonb_object_agg(l.question_id,l.note_id) FROM study_question_notes l JOIN study_live_notes n ON n.user_id=l.user_id AND n.id=l.note_id WHERE l.user_id=$1),'{}'::jsonb))
 FROM study_practice_events WHERE user_id=$1 AND study_date=(now() AT TIME ZONE 'Asia/Shanghai')::date").bind(uid).fetch_one(db).await?)
}
async fn history(db: &PgPool, uid: i32) -> Result<Value> {
    let practice=sqlx::query_scalar::<_,Value>("SELECT jsonb_build_object('day',study_date,'count',sum(attempts),'correct',sum(correct)) FROM study_practice_events WHERE user_id=$1 GROUP BY study_date ORDER BY study_date DESC").bind(uid).fetch_all(db).await?;
    let reviews=sqlx::query_scalar::<_,Value>("SELECT jsonb_build_object('date',study_date,'recordCount',record_count,'minutes',minutes,'analysis',analysis) FROM study_nightly_reviews WHERE user_id=$1 ORDER BY study_date DESC").bind(uid).fetch_all(db).await?;
    Ok(json!({"practice":practice,"reviews":reviews}))
}
pub(super) async fn sync(
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    raw: Body,
) -> Result<Json<Value>> {
    let c = auth.config()?;
    c.guard(&h)?;
    let uid = admin(c, &h).await?;
    let body = workspace::body(raw, 64000).await?;
    let b = run("desk.sync", &json!({"owner":uid,"body":body}))?;
    let db = &c.db;
    match field(&b, "type") {
        "denied" => return Err(session::denied()),
        "history" => {
            let mut archive = history(db, uid).await?;
            if body["archive"] == true {
                archive["notes"]=Value::Array(sqlx::query_scalar("SELECT jsonb_build_object('id',id,'title',title,'folder',folder,'date',(updated_at AT TIME ZONE 'Asia/Shanghai')::date) FROM study_live_notes WHERE user_id=$1 ORDER BY updated_at DESC").bind(uid).fetch_all(db).await?);
                archive["questions"]=Value::Array(sqlx::query_scalar("SELECT jsonb_build_object('id',id,'q',q,'a',a,'project',project,'c',c,'archived',archived,'date',(created_at AT TIME ZONE 'Asia/Shanghai')::date) FROM private_questions WHERE user_id=$1 AND project<>'实验结果对比' ORDER BY created_at DESC").bind(uid).fetch_all(db).await?);
            }
            return Ok(Json(archive));
        }
        "questions" => {
            return Ok(Json(
                json!({"items":questions(db,uid,Some(&b["ids"])).await?}),
            ));
        }
        "link" => {
            let changed=sqlx::query("INSERT INTO study_question_notes AS l(user_id,question_id,note_id)
 SELECT q.user_id,q.id,$3::text::uuid FROM private_questions q WHERE q.user_id=$1 AND q.id=$2::text::uuid AND q.project<>'实验结果对比'
 AND ($3::text IS NULL OR EXISTS(SELECT 1 FROM study_live_notes n WHERE n.user_id=q.user_id AND n.id=$3::text::uuid))
 ON CONFLICT(user_id,question_id) DO UPDATE SET note_id=excluded.note_id
 WHERE l.note_id IS NOT DISTINCT FROM $4::text::uuid OR l.note_id IS NOT DISTINCT FROM excluded.note_id
 OR (l.note_id IS NOT NULL AND $4::text IS NULL AND NOT EXISTS(SELECT 1 FROM study_live_notes n WHERE n.user_id=l.user_id AND n.id=l.note_id))")
 .bind(uid).bind(field(&b,"question")).bind(b["note"].as_str()).bind(b["previous"].as_str()).execute(db).await?;
            if changed.rows_affected() != 1 {
                return Err(conflict());
            }
        }
        "sync" => {
            if b["write"] == true {
                sqlx::query("WITH imported AS (
 INSERT INTO study_question_notes(user_id,question_id,note_id)
 SELECT q.user_id,q.id,n.id FROM jsonb_each_text($2::jsonb) l JOIN private_questions q ON q.user_id=$1 AND q.id=l.key::uuid AND q.project<>'实验结果对比'
 JOIN study_live_notes n ON n.user_id=q.user_id AND n.id=l.value::uuid
 ORDER BY q.id ON CONFLICT DO NOTHING)
 INSERT INTO study_practice_events(user_id,event_id,study_date,attempts,correct)
 SELECT $1,e.id,e.day,e.count,e.correct FROM jsonb_to_recordset($3::jsonb) AS e(id text,day date,count integer,correct integer) ORDER BY e.id ON CONFLICT DO NOTHING")
 .bind(uid).bind(&b["links"]).bind(&b["grades"]).execute(db).await?;
            }
        }
        _ => return Err(invalid()),
    }
    Ok(Json(today(db, uid).await?))
}
