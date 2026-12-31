use super::*;
use hmac::{Hmac, Mac};
use sha2::Sha256;
fn date(now: chrono::DateTime<Utc>) -> String {
    (now - chrono::Duration::hours(15)).date_naive().to_string()
}
fn parse(raw: &str) -> Option<Value> {
    let raw = raw.trim();
    let raw = raw
        .strip_prefix("```")
        .and_then(|x| x.strip_suffix("```"))
        .unwrap_or(raw);
    let mut v: Value = serde_json::from_str(
        if raw.get(..4).is_some_and(|s| s.eq_ignore_ascii_case("json")) {
            &raw[4..]
        } else {
            raw
        },
    )
    .ok()?;
    fn text(v: &Value, n: usize) -> Option<String> {
        let s = v.as_str()?;
        (!s.trim().is_empty() && s.encode_utf16().count() <= n).then(|| s.trim().to_owned())
    }
    let mut out = json!({"summary":text(&v["summary"],300)?});
    for k in ["blockers", "nextSteps"] {
        let a = v.get_mut(k)?.as_array()?;
        if a.len() > 3 || k == "nextSteps" && a.is_empty() {
            return None;
        }
        out[k] = json!(a.iter().map(|x| text(x, 160)).collect::<Option<Vec<_>>>()?);
    }
    Some(out)
}
async fn analyze(key: &str, id: i32, input: Value) -> Job<Value> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes())?;
    mac.update(format!("mindstack-study-night/{id}/{}", field(&input, "date")).as_bytes());
    let session = format!("{:x}", mac.finalize().into_bytes());
    let request = json!({"model":"deepseek-v4.1-flash","stream":false,"max_tokens":3200,"temperature":0.2,"messages":[{"role":"system","content":include_str!("nightly.txt").trim()},{"role":"user","content":input.to_string()}]});
    let response = reqwest::Client::builder()
        .timeout(Duration::from_secs(55))
        .redirect(reqwest::redirect::Policy::none())
        .build()?
        .post("https://opencode.ai/inference/go/openai/v1/chat/completions")
        .bearer_auth(key)
        .header("content-type", "application/json")
        .header("User-Agent", "MindStack-Study/1.0")
        .header("x-opencode-session", &session[..32])
        .body(request.to_string())
        .send()
        .await?;
    if !response.status().is_success() {
        eprintln!(
            "OpenCode Go 请求失败（HTTP {}）。",
            response.status().as_u16()
        );
        return Err("未生成复盘".into());
    }
    let v: Value = serde_json::from_slice(&response.bytes().await?)?;
    parse(field(&v["choices"][0]["message"], "content"))
        .ok_or("DeepSeek 返回的复盘格式无效。".into())
}
async fn exists(db: &PgPool, id: i32, d: &str) -> Job<bool> {
    Ok(sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM study_nightly_reviews WHERE user_id=$1 AND study_date=$2::date)").bind(id).bind(d).fetch_one(db).await?)
}
pub(super) async fn generate(file: Option<&String>) -> Job<Value> {
    let db = pool().await?;
    let d = date(Utc::now());
    let owners =
        sqlx::query_scalar::<_, i32>("SELECT id FROM users WHERE role='admin' ORDER BY id LIMIT 2")
            .fetch_all(&db)
            .await?;
    let &[id] = owners.as_slice() else {
        return Err("晚间复盘需要唯一的管理员账号。".into());
    };
    if exists(&db, id, &d).await? {
        return Ok(json!({"date":d,"status":"already_generated"}));
    }
    let mut records:Vec<Value>=sqlx::query_scalar(concat!(include_str!("../../sql/actual-study-days.sql"),"SELECT to_jsonb(r) FROM (SELECT title,track,minutes,outcome,review,count(*) OVER () AS total,sum(minutes) OVER () AS duration FROM dated WHERE actual_date=$3::date ORDER BY (outcome='again') DESC,(outcome='hinted') DESC,recorded_at,id LIMIT 60) r")).bind(id).bind(crate::workspace::forecast_titles()).bind(&d).fetch_all(&db).await?;
    let count = records
        .first()
        .and_then(|r| r["total"].as_i64())
        .unwrap_or(0);
    let minutes = records
        .first()
        .and_then(|r| r["duration"].as_i64())
        .unwrap_or(0);
    let mut analysis = None;
    if count > 0 {
        let key = setting("OPENCODE_GO_API_KEY")
            .filter(|s| !s.trim().is_empty())
            .or_else(|| fs::read_to_string(file?).ok())
            .filter(|s| !s.trim().is_empty())
            .ok_or("找不到 OpenCode Go 密钥。")?;
        let plan: Option<Value> =
            sqlx::query_scalar("SELECT snapshot FROM study_plans WHERE user_id=$1")
                .bind(id)
                .fetch_optional(&db)
                .await?;
        let budget = if let Some(plan) = plan {
            run("plan.schedule",&json!({"plan":plan,"today":d,"first":d,"last":d,"catalog":study::COURSE["catalog"],"records":[]})).map_err(|e|e.1)?[0][1]["budget"].clone()
        } else {
            Value::Null
        };
        for r in &mut records {
            *r = json!({"title":r["title"],"direction":study::label(&study::TRACKS,field(r,"track")),"minutes":r["minutes"],"outcome":study::label(&study::OUTCOMES,field(r,"outcome")),"review":r["review"]})
        }
        analysis=Some(analyze(key.trim(),id,json!({"date":d,"recordCount":count,"minutes":minutes,"budget":budget,"records":records})).await?);
    }
    let saved=sqlx::query("INSERT INTO study_nightly_reviews(user_id,study_date,record_count,minutes,analysis) SELECT id,$2::date,$3,$4,$5 FROM users WHERE id=$1 AND role='admin' ON CONFLICT(user_id,study_date) DO NOTHING").bind(id).bind(&d).bind(count as i32).bind(minutes as i32).bind(analysis).execute(&db).await?.rows_affected();
    if saved == 0 && !exists(&db, id, &d).await? {
        return Err("无法将复盘保存到管理员账号。".into());
    }
    Ok(
        json!({"date":d,"status":if saved==0{"already_generated"}else if count==0{"no_records"}else{"generated"}}),
    )
}
#[test]
fn cutoff_and_analysis() {
    for (hour, day) in [(14, "2026-12-28"), (15, "2026-12-29")] {
        assert_eq!(
            date(format!("2026-12-29T{hour}:59:00Z").parse().unwrap()),
            day
        )
    }
    assert!(parse(r#"{"summary":"a","blockers":[],"nextSteps":[]}"#).is_none());
    assert_eq!(
        parse(r#"{"summary":" a ","blockers":[],"nextSteps":[" b "]}"#).unwrap()["nextSteps"][0],
        "b"
    );
}
