use super::*;
struct Snapshot {
    overview: Value,
    input: Vec<Value>,
    selected: Vec<Value>,
    fingerprint: String,
}
async fn snapshot(db: &PgPool, user: i32) -> Result<Snapshot> {
    let mut notes = materials(db, user, None, false).await?;
    let mut questions = HashMap::new();
    for n in &mut notes {
        for q in rows(&n["quiz"]) {
            questions.insert(
                format!("{}{}", field(n, "id"), review::key(q)),
                q["question"].clone(),
            );
        }
        n["quizzes"] = json!(rows(&n["quiz"]).len());
        n["practice"] = n["quiz"][0]["question"].clone();
        if n["title"] == "" {
            n["title"] = json!("未命名笔记")
        }
        let text = field(n, "text");
        if text.chars().count() > 1400 {
            n["text"] = json!(format!(
                "{}\n…\n{}",
                short(text, 700),
                text.chars()
                    .rev()
                    .take(700)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<String>()
            ))
        }
    }
    let history:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',note_id,'key',card_key,'rating',rating,'at',floor(extract(epoch FROM reviewed_at)*1000)::bigint) FROM study_review_log WHERE user_id=$1 AND reviewed_at>now()-interval '30 days' ORDER BY reviewed_at DESC LIMIT 2000").bind(user).fetch_all(db).await?;
    let attempts: Vec<_> = history
        .into_iter()
        .filter_map(|mut a| {
            a["question"] = questions
                .get(&format!("{}{}", field(&a, "id"), field(&a, "key")))?
                .clone();
            Some(a)
        })
        .collect();
    let deck = review::deck(db, user, None, false).await?;
    let edges = edges(db, user).await?;
    let focus = field(&deck["settings"], "focus");
    let diag = run(
        "insights.diagnose",
        &json!({"topics":notes,"attempts":attempts}),
    )?;
    let weak = rows(&diag["weak"]);
    let path = run(
        "insights.recommend",
        &json!({"notes":notes,"weak":weak,"edges":edges,"focus":focus}),
    )?;
    let mut selected = vec![];
    for item in rows(&path).iter().chain(notes.iter()) {
        if let Some(n) = notes
            .iter()
            .find(|n| n["id"] == item["id"] && n["text"] != "")
            && !selected.contains(n)
        {
            selected.push(n.clone())
        }
        if selected.len() >= 10 {
            break;
        }
    }
    let input:Vec<_>=selected.iter().enumerate().map(|(i,n)|{
let related:Vec<_>=selected.iter().enumerate().filter_map(|(j,b)|edges.iter().any(|e|e["a"]==n["id"]&&e["b"]==b["id"]||e["b"]==n["id"]&&e["a"]==b["id"]).then_some(j+1)).collect();
let weak:Vec<_>=weak.iter().filter(|w|w["id"]==n["id"]).take(2).map(|w|&w["question"]).collect();
json!({"index":i+1,"title":n["title"],"folder":n["folder"],"body":n["text"],"focus":!focus.is_empty()&&n["folder"]==focus,"weak":weak,"related":related})
}).collect();
    let versions: Vec<_> = selected
        .iter()
        .map(|n| json!([n["id"], n["revision"]]))
        .collect();
    let steps: Vec<_> = rows(&path)
        .iter()
        .map(|n| json!([n["id"], n["revision"], n["reason"], n["task"]]))
        .collect();
    let fingerprint = format!(
        "{:x}",
        Sha256::digest(json!([input, versions, steps]).to_string())
    );
    let cache:Value=sqlx::query_scalar("SELECT content||jsonb_build_object('generated',generated_at) FROM study_insights WHERE user_id=$1 AND fingerprint=$2").bind(user).bind(&fingerprint).fetch_optional(db).await?.unwrap_or(Value::Null);
    let mut overview = if cache.is_null() {
        let points: Vec<_> = selected
            .iter()
            .take(3)
            .map(|n| {
                let text = field(n, "text");
                let quote = short(
                    text.lines()
                        .find(|s| s.chars().count() >= 10 && !s.contains("AI 提炼"))
                        .unwrap_or(text),
                    120,
                );
                json!({"id":n["id"],"title":n["title"],"point":quote,"quote":quote})
            })
            .collect();
        json!({"points":points,"path":path,"generated":null})
    } else {
        cache
    };
    if let Some(steps) = overview["path"].as_array_mut() {
        for s in steps {
            s["done"] = json!(
                notes
                    .iter()
                    .any(|n| n["id"] == s["id"] && n["done"] == true)
            )
        }
    }
    overview["reviewed"] = diag["reviewed"].clone();
    overview["weak"] = json!(&weak[..weak.len().min(5)]);
    overview["due"] = json!(rows(&deck["cards"]).len());
    overview["goal"] = deck["settings"]["goal"].clone();
    overview["completed"] = deck["completed"].clone();
    overview["covered"] = json!(selected.len());
    Ok(Snapshot {
        overview,
        input,
        selected,
        fingerprint,
    })
}
pub(super) async fn handle(
    c: &Config,
    user: i32,
    op: &str,
    b: &Value,
    peer: SocketAddr,
) -> Result<Value> {
    let db = &c.db;
    if op == "step" {
        let on = b["done"] == true;
        let sql = if on {
            "INSERT INTO study_path_progress(user_id,note_id,revision) SELECT user_id,id,revision FROM study_live_notes WHERE user_id=$1 AND id=$2::text::uuid AND revision=$3 ON CONFLICT(user_id,note_id) DO UPDATE SET revision=EXCLUDED.revision"
        } else {
            "DELETE FROM study_path_progress WHERE user_id=$1 AND note_id=$2::text::uuid AND revision=$3"
        };
        if sqlx::query(sql)
            .bind(user)
            .bind(field(b, "id"))
            .bind(number(b, "revision")?)
            .execute(db)
            .await?
            .rows_affected()
            == 0
            && on
        {
            return Err(conflict());
        }
        return Ok(json!({"ok":true}));
    }
    let s = snapshot(db, user).await?;
    if op == "read" || s.input.is_empty() || op != "refresh" && !s.overview["generated"].is_null() {
        return Ok(s.overview);
    }
    let ai = provider::Model::new(c, user, peer, "insights").await?;
    let raw = ai.ask("insights", Value::Array(s.input)).await?;
    let digest = run(
        "insights.digest",
        &json!({"notes":s.selected,"value":raw,"path":s.overview["path"]}),
    )?;
    if digest.is_null() {
        return Err(bad_ai());
    }
    let mut latest = snapshot(db, user).await?;
    if s.fingerprint != latest.fingerprint {
        return Err(conflict());
    }
    latest.overview["generated"]=sqlx::query_scalar("INSERT INTO study_insights(user_id,fingerprint,content) VALUES($1,$2,$3) ON CONFLICT(user_id) DO UPDATE SET fingerprint=EXCLUDED.fingerprint,content=EXCLUDED.content,generated_at=now() RETURNING to_jsonb(generated_at)").bind(user).bind(&s.fingerprint).bind(&digest).fetch_one(db).await?;
    for k in ["points", "path"] {
        latest.overview[k] = digest[k].clone()
    }
    Ok(latest.overview)
}
