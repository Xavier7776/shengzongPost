use super::*;
use chrono::{Datelike, Duration, NaiveDate, Utc};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use std::io::Cursor;
const FOLDERS: [&str; 6] = [
    "Java 学习",
    "LeetCode 算法学习",
    "论文实验结果",
    "论文答辩 / 开题答辩",
    "论文答辩 / 正式答辩",
    "待定",
];

pub(super) async fn handle(
    db: &PgPool,
    user: i32,
    op: &str,
    b: &Value,
    ai: &provider::Model,
) -> Result<Value> {
    match op {
        "question" => {
            let data = run("learning.question", &json!({"data":b}))?;
            if data.is_null() {
                return Err(invalid());
            }
            let raw = ai.ask(op, data).await?;
            let out = run(
                "learning.question",
                &json!({"data":raw,"needQ":!field(b,"q").trim().is_empty(),"needA":!field(b,"a").trim().is_empty()}),
            )?;
            if out.is_null() {
                return Err(bad_ai());
            }
            Ok(out)
        }
        "plan" => plan(db, user, b, ai).await,
        "format" => layout(field(b, "text"), ai).await,
        "saved" | "staged" => analyze(db, user, op == "staged", b, ai).await,
        _ => Err(invalid()),
    }
}
async fn plan(db: &PgPool, user: i32, b: &Value, ai: &provider::Model) -> Result<Value> {
    let input = run("learning.proposal", b)?;
    let date = field(&input, "date")
        .parse::<NaiveDate>()
        .map_err(|_| invalid())?;
    let today = (Utc::now() + Duration::hours(8)).date_naive().to_string();
    let records = workspace::records(db, user).await?;
    let schedule = run(
        "plan.schedule",
        &json!({"plan":input["plan"],"today":today,"first":input["date"],"last":(date+Duration::days(7)).to_string(),"records":records,"catalog":crate::study::COURSE["catalog"]}),
    )?;
    let mut days = vec![];
    for row in rows(&schedule) {
        let Some(key) = row[0].as_str() else { continue };
        let d = &row[1];
        let pref = &input["plan"]["days"][key];
        let preferences = if pref.is_null() {
            json!({"minutes":null,"mode":"normal","focus":"balanced","extra":null})
        } else {
            pref.clone()
        };
        let tasks:Vec<_>=rows(&d["tasks"]).iter().take(8).map(|t|json!({"title":t["title"],"track":t["track"],"minutes":t["minutes"],"kind":if t["review"]==true{"review"}else if t["practice"]==true{"practice"}else{"new"}})).collect();
        let java: i64 = rows(&d["completed"])
            .iter()
            .filter(|e| e["track"] == "backend")
            .filter_map(|e| e["minutes"].as_i64())
            .sum();
        days.push(json!({"date":key,"weekday":key.parse::<NaiveDate>().map_err(|_|invalid())?.weekday().num_days_from_sunday(),"preferences":preferences,"stage":d["stage"]["title"],"minutes":d["budget"],"spent":d["spent"],"sundayRest":d["sundayRest"],"paused":d["paused"],"dueReviews":d["dueCount"],"timeLeftBeforeTasks":(number(d,"budget")?-number(d,"spent")?).max(0),"completedJavaMinutes":java,"tasks":tasks}))
    }
    let v=ai.ask("plan",json!({"today":today,"selectedDate":input["date"],"request":input["instruction"],"schedule":days})).await?;
    let changes = v["changes"].as_array().ok_or_else(bad_ai)?;
    if changes.len() > 7
        || !valid(
            field(&v, "explanation"),
            if changes.is_empty() { 1200 } else { 400 },
        )
    {
        return Err(bad_ai());
    }
    let mut sorted = std::collections::BTreeMap::new();
    for change in changes {
        let day = field(change, "date");
        let d = days.iter().find(|x| x["date"] == day).ok_or_else(bad_ai)?;
        if d["sundayRest"] == true || d["paused"] == true {
            return Err(Failure(
                StatusCode::UNPROCESSABLE_ENTITY,
                "该日期已暂停或固定休息。",
            ));
        }
        let mut updated = input["plan"].clone();
        updated["days"][day] = change["day"].clone();
        let normalized = run(
            "learning.proposal",
            &json!({"snapshot":updated,"date":day,"instruction":input["instruction"]}),
        )?;
        if normalized.is_null()
            || sorted
                .insert(
                    day,
                    json!({"date":day,"day":normalized["plan"]["days"][day]}),
                )
                .is_some()
        {
            return Err(bad_ai());
        }
    }
    Ok(
        json!({"proposal":{"explanation":v["explanation"],"changes":sorted.into_values().collect::<Vec<_>>()}}),
    )
}
async fn layout(source: &str, ai: &provider::Model) -> Result<Value> {
    let mut lines = vec![];
    let mut fenced = false;
    for row in source.replace("\r\n", "\n").replace('\r', "\n").lines() {
        let trim = row.trim();
        if trim.is_empty() {
            continue;
        }
        let fence = trim.starts_with("~~~") || trim.starts_with("```");
        if fenced || fence || row.starts_with("    ") || row.starts_with('\t') {
            lines.push((row.to_owned(), Some("code")));
            fenced ^= fence;
            continue;
        }
        let answer = ["参考答案", "答案", "回答", "答：", "答:", "A:", "A："]
            .iter()
            .any(|s| trim.starts_with(s));
        if answer || trim.contains("://") {
            lines.push((trim.to_owned(), answer.then_some("answer")));
            continue;
        }
        for s in trim
            .split_inclusive('？')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            lines.push((s.to_owned(), s.ends_with(['？', '?']).then_some("question")))
        }
    }
    if lines.is_empty() || lines.len() > 300 {
        return Err(invalid());
    }
    let input = Value::Array(
        lines
            .iter()
            .enumerate()
            .map(|(i, (s, _))| json!([i + 1, s]))
            .collect(),
    );
    let raw = ai.ask("format", input).await?;
    if !valid(field(&raw, "title"), 80)
        || !FOLDERS.contains(&field(&raw, "folder"))
        || rows(&raw["kinds"]).len() != lines.len()
    {
        return Err(bad_ai());
    }
    let mut kinds = vec![];
    for (i, (_, local)) in lines.iter().enumerate() {
        let k = raw["kinds"][i].as_str().ok_or_else(bad_ai)?;
        if !(i == 0 && k == "title"
            || matches!(
                k,
                "question" | "answer" | "heading" | "paragraph" | "bullet" | "code"
            ))
        {
            return Err(bad_ai());
        }
        kinds.push(if k == "code" { k } else { local.unwrap_or(k) })
    }
    Ok(json!({"title":field(&raw,"title").trim(),"folder":raw["folder"],"kinds":kinds}))
}
fn clean_image(data: String) -> Result<String> {
    let (_, bytes) = image_bytes(&data)?;
    let mut decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| invalid())?
        .into_decoder()
        .map_err(|_| invalid())?;
    let (w, h) = decoder.dimensions();
    if w == 0 || h == 0 || w.saturating_mul(h) > 16000000 || decoder.total_bytes() > 128000000 {
        return Err(invalid());
    }
    let orientation = decoder.orientation().map_err(|_| invalid())?;
    let mut img = DynamicImage::from_decoder(decoder).map_err(|_| invalid())?;
    img.apply_orientation(orientation);
    if w.max(h) > 2200 {
        img = img.resize(2200, 2200, image::imageops::FilterType::Triangle)
    }
    let mut bytes = Cursor::new(Vec::new());
    img.write_to(&mut bytes, ImageFormat::Png)
        .map_err(|_| invalid())?;
    Ok(format!(
        "data:image/png;base64,{}",
        STANDARD.encode(bytes.into_inner())
    ))
}
pub(super) fn analysis(v: &Value, staged: bool) -> Result<Value> {
    let mut a = json!({});
    for (k, n) in [
        ("title", 120),
        ("folder", 60),
        ("heading", 120),
        ("summary", 800),
        ("code", 16000),
        ("explanation", 3000),
        ("uncertain", 1000),
    ] {
        let s = v[k].as_str().ok_or_else(bad_ai)?;
        if s.encode_utf16().count() > n || matches!(k, "title" | "summary") && s.trim().is_empty() {
            return Err(bad_ai());
        }
        a[k] = json!(if matches!(k, "title" | "folder") {
            s.trim()
        } else {
            s
        })
    }
    for (k, n) in [("points", 12), ("quiz", 3)] {
        let list = v[k].as_array().ok_or_else(bad_ai)?;
        if list.len() > n
            || list.iter().any(|q| {
                if k == "quiz" {
                    !valid(field(q, "question"), 500) || !valid(field(q, "answer"), 1600)
                } else {
                    !valid(q.as_str().unwrap_or(""), 1800)
                }
            })
        {
            return Err(bad_ai());
        }
        a[k] = v[k].clone()
    }
    if staged && (v["categoryConfidence"] == "low" || !FOLDERS.contains(&field(&a, "folder"))) {
        a["folder"] = json!("待定")
    }
    Ok(a)
}
fn proposal(v: &Value, mut a: Value, choices: &[Value], pinned: bool) -> Value {
    let selected = v["match"]
        .as_u64()
        .and_then(|i| i.checked_sub(1))
        .and_then(|i| choices.get(i as usize));
    let mut target = if pinned {
        choices.first()
    } else {
        selected.or_else(|| {
            choices.iter().find(|n| {
                n["title"] == a["title"]
                    && (!FOLDERS.contains(&field(n, "folder")) || n["folder"] == a["folder"])
            })
        })
    };
    let high = v["confidence"] == "high" && field(&a, "uncertain").trim().is_empty();
    let relation = field(v, "relation");
    let mut reason = short(field(v, "reason"), 200);
    let action = if !pinned
        && target.is_none()
        && v["match"] == 0
        && (relation == "review" || relation == "new" && !high)
    {
        a["folder"] = json!("待定");
        reason = "归入待定，保留原图供核对。".into();
        "new"
    } else if !pinned
        && target
            .is_some_and(|n| FOLDERS.contains(&field(n, "folder")) && n["folder"] != a["folder"])
        && matches!(relation, "merge" | "duplicate")
    {
        target = None;
        reason = "分类与候选笔记不同，请核对后另存或选择合并位置。".into();
        "review"
    } else if relation == "duplicate" && target.is_some() {
        "duplicate"
    } else if high
        && target.is_some()
        && (relation == "merge" && selected == target
            || pinned && relation == "new" && v["match"] == 0)
    {
        "merge"
    } else if high && relation == "new" && v["match"] == 0 && target.is_none() && !pinned {
        "new"
    } else {
        "review"
    };
    json!({"analysis":a,"action":action,"target":target.map(|n|&n["id"]),"revision":target.map_or(json!(0),|n|n["revision"].clone()),"reason":reason})
}
async fn analyze(
    db: &PgPool,
    user: i32,
    staged: bool,
    b: &Value,
    ai: &provider::Model,
) -> Result<Value> {
    let style = field(b, "style");
    if !matches!(style, "智能整理" | "讲透原理" | "考点速记") {
        return Err(invalid());
    }
    let image_id = field(b, "imageId");
    let id = b["id"].as_str();
    let pinned = staged && b["pinned"] == true && id.is_some();
    let data: Option<String> = if staged {
        sqlx::query_scalar(
            "SELECT image FROM study_note_inbox WHERE user_id=$1 AND id=$2::text::uuid",
        )
        .bind(user)
        .bind(image_id)
        .fetch_optional(db)
        .await?
    } else {
        sqlx::query_scalar("SELECT image FROM study_note_images i JOIN study_live_notes n ON i.user_id=n.user_id AND i.note_id=n.id WHERE i.user_id=$1 AND i.id=$2::text::uuid AND n.id=$3::text::uuid AND i.removed_at IS NULL").bind(user).bind(image_id).bind(id).fetch_optional(db).await?
    };
    let data = data.ok_or_else(missing)?;
    let png = tokio::task::spawn_blocking(move || clean_image(data))
        .await
        .map_err(|_| invalid())??;
    let mut choices = vec![];
    let mut system = format!("{}{}", provider::prompt("analyze"), provider::prompt(style));
    let context = if staged {
        system.push_str(provider::prompt("classify"));
        choices = materials(db, user, id, pinned).await?;
        choices.sort_by_key(|n| {
            if n["id"] == b["id"] {
                0
            } else if n["id"] == b["last"] {
                1
            } else {
                2
            }
        });
        choices.truncate(15);
        json!({"candidates":choices.iter().enumerate().map(|(i,n)|json!({"index":i+1,"title":n["title"],"folder":n["folder"],"excerpt":short(field(n,"text"),520),"current":n["id"]==b["id"],"previous":n["id"]==b["last"],"pinned":pinned})).collect::<Vec<_>>()})
    } else {
        json!({"existingNote":b["context"]})
    };
    let raw=ai.send(&system,json!([{"type":"text","text":context.to_string()},{"type":"image_url","image_url":{"url":png}}])).await?;
    let a = analysis(&raw, staged)?;
    if !staged {
        return Ok(a);
    }
    let plan = proposal(&raw, a, &choices, pinned);
    if sqlx::query("UPDATE study_note_inbox SET plan=$3 WHERE user_id=$1 AND id=$2::text::uuid")
        .bind(user)
        .bind(image_id)
        .bind(&plan)
        .execute(db)
        .await?
        .rows_affected()
        != 1
    {
        return Err(conflict());
    }
    Ok(plan)
}
