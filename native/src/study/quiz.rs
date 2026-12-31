use super::*;

pub(super) static LESSONS: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../assets/article-quizzes.json")).unwrap()
});

pub(super) fn questions(id: &str) -> &'static [Value] {
    rows(&LESSONS[id]["questions"])
}

pub(super) fn assign(task: &mut Value, records: &Value, date: &str) {
    let id = field(task, "id");
    let choices = questions(id);
    if choices.is_empty() {
        return;
    }
    let title = field(task, "title");
    let legacy = title.replace(" · 自测", " · 复述");
    let attempts = rows(records)
        .iter()
        .filter(|r| field(r, "date") < date && (r["title"] == title || r["title"] == legacy))
        .count();
    let index = attempts % choices.len();
    task["question"] = choices[index][0].clone();
    task["variant"] = index.into();
}

// Both scheduled reviews and explicit exams use server-owned questions,
// date and review status. An unrated answer is due again tomorrow.
pub(super) fn answer(day: &Value, body: &Value) -> Result<Value> {
    let stale = || Failure(StatusCode::CONFLICT, "题目或日期已变化，请重新读取计划。");
    let entry = &body["entry"];
    let extra;
    let task = if body["exam"] == true {
        let variant = body["variant"]
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(stale)?;
        extra = lessons::exam(field(body, "unit"), variant).map_err(|_| stale())?;
        &extra
    } else {
        rows(&day["tasks"])
            .iter()
            .find(|t| {
                t["id"] == body["unit"]
                    && t["question"].is_string()
                    && t["variant"] == body["variant"]
            })
            .ok_or_else(stale)?
    };
    if entry["date"] != day["date"] {
        return Err(stale());
    }
    let answer = field(entry, "note");
    if answer.trim().is_empty() || answer.encode_utf16().count() > 3500 {
        return Err(Failure(
            StatusCode::BAD_REQUEST,
            "请填写回答，最多 3500 字。",
        ));
    }
    let note = format!("题目：{}\n我的回答：\n{answer}", field(task, "question"));
    Ok(json!({"type":"create","entry":{
        "id":entry["id"], "date":day["date"], "recordedAt":Utc::now().timestamp_millis(),
        "minutes":entry["minutes"],"track":task["track"],"title":task["title"],
        "note":note,"review":true,"outcome":"again"
    }}))
}

pub(super) fn mastery(outcome: &str) -> &'static str {
    match outcome {
        "independent" => "已掌握",
        "hinted" => "部分掌握",
        _ => "需再练",
    }
}

struct Attempt<'a> {
    unit: &'static str,
    pair: &'static Value,
    answer: &'a str,
    report: Option<&'a str>,
}

fn attempt(record: &Value) -> Option<Attempt<'_>> {
    let note = field(record, "note");
    let (report, raw) = match note.split_once("\n\n题目：") {
        Some((report, rest)) if report.starts_with("AI 批改 · ") => (Some(report), rest),
        _ => (None, note.strip_prefix("题目：")?),
    };
    let (prompt, answer) = raw.split_once("\n我的回答：\n")?;
    let unit = rows(&COURSE["catalog"])
        .iter()
        .find(|u| u["title"] == record["title"])?;
    let unit = field(unit, "id");
    let pair = questions(unit).iter().find(|q| q[0] == prompt)?;
    Some(Attempt {
        unit,
        pair,
        answer,
        report,
    })
}

fn assessment(raw: &Value, original: &str) -> Option<(&'static str, String)> {
    let score = raw["score"].as_u64()?;
    let outcome = match score {
        85..=100 => "independent",
        60..=84 => "hinted",
        0..=59 => "again",
        _ => return None,
    };
    let line = |key| {
        field(raw, key)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let feedback = line("feedback");
    let practice = line("practice");
    if feedback.is_empty()
        || practice.is_empty()
        || feedback.contains('\0')
        || practice.contains('\0')
    {
        return None;
    }
    let note = format!(
        "AI 批改 · {score} 分 · {}\n{feedback}\n下一步：{practice}\n\n{original}",
        mastery(outcome)
    );
    (note.encode_utf16().count() <= 4000).then_some((outcome, note))
}

// The attempt has already committed. Never hold a connection during inference,
// and never overwrite another tab's grade, edit or deletion.
pub(crate) async fn grade(
    c: &session::Config,
    owner: i32,
    peer: std::net::SocketAddr,
    id: &str,
) -> Result<bool> {
    let record = sqlx::query_scalar::<_, Value>(
        "SELECT jsonb_build_object('note',note,'title',title) FROM study_records
         WHERE user_id=$1 AND id=$2 AND revision=1 AND review AND outcome='again'
         AND NOT sync_removed AND study_date=(now() AT TIME ZONE 'Asia/Shanghai')::date",
    )
    .bind(owner)
    .bind(id)
    .fetch_optional(&c.db)
    .await?
    .ok_or_else(missing)?;
    let a = attempt(&record)
        .filter(|a| a.report.is_none() && !a.answer.trim().is_empty())
        .ok_or_else(missing)?;
    let input = json!({"question":a.pair[0],"reference":a.pair[1],"answer":a.answer});
    let raw = library::assess_quiz(c, owner, peer, input).await?;
    let Some((outcome, note)) = assessment(&raw, field(&record, "note")) else {
        return Ok(false);
    };
    let updated = sqlx::query(
        "UPDATE study_records SET outcome=$3,note=$4,revision=revision+1
        WHERE user_id=$1 AND id=$2 AND revision=1 AND NOT sync_removed AND note=$5",
    )
    .bind(owner)
    .bind(id)
    .bind(outcome)
    .bind(note)
    .bind(field(&record, "note"))
    .execute(&c.db)
    .await?;
    Ok(updated.rows_affected() == 1)
}

pub(super) fn is_answer(record: &Value) -> bool {
    record["review"] == true && attempt(record).is_some()
}

pub(super) fn answered(record: &Value, pair: &Value) -> bool {
    record["review"] == true && attempt(record).is_some_and(|a| a.pair == pair)
}

pub(super) fn feedback(day: &Value, record: &Value) -> Markup {
    html! {
        div data-feedback {
            @if let Some(a) = attempt(record).filter(|_| record["review"]==true) {
                @if let Some(report) = a.report {
                    p data-assessment {(report)}
                } @else if record["revision"] == 1 {
                    p {"回答已保存。AI 暂未给出有效评分，先按「需再练」安排。"}
                    form method="post" data-regrade=(field(record,"id")) {
                        button type="submit" class=(forms::button(false)) {"重新批改"}
                    }
                } @else {
                    p {"已按自评安排复习。"}
                }
                @if let Some(date) = day["quizDue"][a.unit].as_str() {
                    p {"下次复习到期日 "(date)"，休息日或时间不足时顺延。"}
                }
                p {(a.pair[0].as_str().unwrap_or_default())}
                strong {"我的回答"}
                pre {(a.answer)}
                strong {"参考解法"}
                pre {(a.pair[1].as_str().unwrap_or_default())}
                @let base=a.unit.trim_end_matches("-recall");
                p { a href=(format!("/study?lesson={base}")) class="text-blue-700 underline" {"回看图解与代码"} " · "
                    a href="/study?exam=all" class="text-blue-700 underline" {"继续考试"} }
                @if a.report.is_none() {
                    form method="post" data-grade=(record.to_string()) {
                        label class=(forms::LABEL) {"也可以对照要点自评"
                            select name="outcome" class=(forms::control()) {
                                (forms::options(&[("independent","已掌握"),("hinted","部分掌握"),("again","需再练")],field(record,"outcome")))
                            }
                        }
                        button type="submit" class=(forms::button(true)) {"保存自评"}
                    }
                }
            } @else {
                @let unit = rows(&COURSE["catalog"]).iter().find(|u|u["title"]==record["title"]);
                @if let Some(task) = unit { (guides::render(field(task,"id"))) }
                @if let Some(url) = unit.and_then(|u|u["url"].as_str()).filter(|s|s.starts_with("https://")) {
                    a href=(url) target="_blank" rel="noreferrer" class="text-blue-700 underline" {
                        (if record["track"]=="algorithm" {"打开题目"} else {"查看学习资料"})
                    }
                }
                @if let Some(base) = unit.and_then(|u|field(u,"id").strip_suffix("-read")) {
                    (lessons::render(base))
                }
                @if !field(record,"note").trim().is_empty(){
                    strong {"学习笔记"}
                    p {(field(record,"note"))}
                } @else {
                    p {"这次没有填写笔记。"}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_grades_and_lossless_answer() {
        let note = "题目：foo\n我的回答：\nAI 批改 · 100 分";
        for (score, expected) in [
            (0, "again"),
            (59, "again"),
            (60, "hinted"),
            (84, "hinted"),
            (85, "independent"),
            (100, "independent"),
        ] {
            let raw = json!({"score":score,"feedback":"内容\n\n题目：x","practice":"再写一次","outcome":"independent"});
            let (result, text) = assessment(&raw, note).unwrap();
            assert_eq!(result, expected);
            assert!(text.ends_with(note));
        }
        for score in [
            json!(-1),
            json!(101),
            json!(70.5),
            json!("100"),
            Value::Null,
        ] {
            assert!(
                assessment(&json!({"score":score,"feedback":"a","practice":"b"}), note).is_none()
            );
        }
        assert!(assessment(&json!({"score":95,"feedback":"a"}), note).is_none());
        assert!(
            assessment(
                &json!({"score":95,"feedback":"a","practice":"b"}),
                &"x".repeat(4000)
            )
            .is_none()
        );
    }
}
