use super::*;
pub(super) async fn settings(db: &PgPool, user: i32, s: &Value) -> Result<()> {
    if run("review.settings", s)? != true {
        return Err(invalid());
    }
    sqlx::query("INSERT INTO study_review_settings(user_id,goal,new_limit,focus,weak_first) VALUES($1,$2,$3,$4,$5) ON CONFLICT(user_id) DO UPDATE SET goal=EXCLUDED.goal,new_limit=EXCLUDED.new_limit,focus=EXCLUDED.focus,weak_first=EXCLUDED.weak_first")
 .bind(user).bind(number(s,"goal")?).bind(number(s,"newLimit")?).bind(field(s,"focus")).bind(s["weakFirst"]==true).execute(db).await?;
    Ok(())
}
pub(super) fn key(card: &Value) -> String {
    format!(
        "{:x}",
        Sha256::digest(
            json!([field(card, "question").trim(), field(card, "answer").trim()]).to_string()
        )
    )
}
pub(super) async fn grade(db: &PgPool, user: i32, b: &Value) -> Result<()> {
    let id = field(b, "id");
    let k = field(b, "key");
    let attempt = number(b, "attempts")?;
    let n:Value=sqlx::query_scalar("SELECT jsonb_build_object('quiz',n.quiz,'revision',n.revision,'minutes',COALESCE(r.interval_minutes,0),'attempts',COALESCE(r.attempts,0)) FROM study_live_notes n LEFT JOIN study_note_reviews r ON r.user_id=n.user_id AND r.note_id=n.id AND r.card_key=$3 WHERE n.user_id=$1 AND n.id=$2::text::uuid").bind(user).bind(id).bind(k).fetch_optional(db).await?.ok_or_else(conflict)?;
    if n["attempts"] != attempt || !rows(&n["quiz"]).iter().any(|q| key(q) == k) {
        return Err(conflict());
    }
    let minutes = run(
        "review.interval",
        &json!({"previous":n["minutes"],"grade":b["grade"]}),
    )?
    .as_i64()
    .ok_or_else(invalid)? as i32;
    let result=sqlx::query("WITH graded AS (INSERT INTO study_note_reviews AS r(user_id,note_id,card_key,interval_minutes,due_at)
 SELECT user_id,id,$3,$4,now()+$4::int*interval '1 minute' FROM study_live_notes WHERE user_id=$1 AND id=$2::text::uuid AND revision=$5
 ON CONFLICT(user_id,note_id,card_key) DO UPDATE SET interval_minutes=EXCLUDED.interval_minutes,attempts=r.attempts+1,due_at=EXCLUDED.due_at WHERE r.attempts=$6 AND r.due_at<=now()
 RETURNING user_id,note_id,card_key,attempts)
 INSERT INTO study_review_log(user_id,note_id,card_key,attempt,rating) SELECT user_id,note_id,card_key,attempts,$7 FROM graded")
.bind(user).bind(id).bind(k).bind(minutes).bind(number(&n,"revision")?).bind(attempt).bind(field(b,"grade")).execute(db).await?;
    if result.rows_affected() != 1 {
        return Err(conflict());
    }
    Ok(())
}
pub(super) async fn deck(db: &PgPool, user: i32, id: Option<&str>, extra: bool) -> Result<Value> {
    let now = chrono::Utc::now().timestamp_millis();
    let start = (now + 28800000).div_euclid(86400000) * 86400000 - 28800000;
    let (settings,log,notes)=tokio::try_join!(
 sqlx::query_scalar::<_,Value>("SELECT jsonb_build_object('goal',goal,'newLimit',new_limit,'focus',focus,'weakFirst',weak_first) FROM study_review_settings WHERE user_id=$1").bind(user).fetch_optional(db),
 sqlx::query_as::<_,(String,bool)>("SELECT note_id::text||card_key,bool_or(attempt=1) FROM study_review_log l WHERE user_id=$1 AND EXISTS(SELECT FROM study_live_notes n WHERE n.user_id=l.user_id AND n.id=l.note_id) AND reviewed_at>=to_timestamp($2::bigint/1000) AND reviewed_at<to_timestamp($3::bigint/1000) GROUP BY note_id,card_key").bind(user).bind(start).bind(start+86400000).fetch_all(db),
 sqlx::query_scalar::<_,Value>("SELECT to_jsonb(s) FROM (SELECT id,title,folder,quiz,
 (SELECT jsonb_object_agg(card_key,jsonb_build_object('minutes',interval_minutes,'attempts',attempts,
 'weak',COALESCE((SELECT rating <> 'good' FROM study_review_log l WHERE l.user_id=r.user_id AND l.note_id=r.note_id AND l.card_key=r.card_key AND l.attempt=r.attempts),interval_minutes<=1440),'due',floor(extract(epoch FROM due_at)*1000)::bigint))
 FROM study_note_reviews r WHERE r.user_id=n.user_id AND r.note_id=n.id) AS progress FROM study_live_notes n
 WHERE user_id=$1 AND ($2::text::uuid IS NULL OR id=$2::text::uuid) AND jsonb_array_length(quiz)>0 ORDER BY updated_at DESC) s").bind(user).bind(id).fetch_all(db)
)?;
    let settings =
        settings.unwrap_or_else(|| json!({"goal":10,"newLimit":5,"focus":"","weakFirst":true}));
    let seen: HashMap<_, _> = log.into_iter().collect();
    let introduced = seen.values().filter(|s| **s).count();
    let mut cards = vec![];
    let mut meta = vec![];
    for n in notes {
        let mut unique = std::collections::HashSet::new();
        for q in rows(&n["quiz"]) {
            let k = key(q);
            if !unique.insert(k.clone()) {
                continue;
            }
            let mut item = n["progress"][&k].clone();
            if item.is_null() {
                item = json!({"minutes":0,"attempts":0,"due":0,"weak":false})
            }
            item["folder"] = n["folder"].clone();
            item["retry"] = json!(seen.contains_key(&format!("{}{k}", field(&n, "id"))));
            meta.push(item.clone());
            item.as_object_mut().unwrap().remove("retry");
            for attr in ["id", "title"] {
                item[attr] = n[attr].clone()
            }
            for attr in ["question", "answer"] {
                item[attr] = q[attr].clone()
            }
            item["key"] = json!(k);
            cards.push(item);
        }
    }
    let mut queue = run(
        "review.schedule",
        &json!({"cards":meta,"settings":settings,"completed":seen.len(),"introduced":introduced,"now":now,"unlimited":extra||id.is_some()}),
    )?;
    let indices = queue
        .as_object_mut()
        .ok_or_else(invalid)?
        .remove("indices")
        .ok_or_else(invalid)?;
    queue["cards"] = Value::Array(
        rows(&indices)
            .iter()
            .filter_map(|v| cards.get(v.as_u64()? as usize).cloned())
            .collect(),
    );
    queue["total"] = json!(cards.len());
    queue["settings"] = settings;
    queue["completed"] = json!(seen.len());
    queue["introduced"] = json!(introduced);
    Ok(queue)
}
