use crate::{
    layout::{icon, view},
    session::Auth,
    *,
};
use axum::{Extension, http::HeaderMap};
use chrono::{Datelike, Duration as Span, NaiveDate, Utc};
use maud::{Markup, html};
use std::sync::LazyLock;
mod forms;
mod guides;
mod lessons;
mod quiz;
pub(crate) use quiz::grade;

pub(crate) static COURSE: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("../assets/curriculum.json")).unwrap());
pub(crate) const TRACKS: [(&str, &str); 6] = [
    ("algorithm", "算法题"),
    ("backend", "Java 后端"),
    ("ai", "AI 系统工程"),
    ("project", "项目实践"),
    ("hardware", "嵌入式与硬件"),
    ("other", "其他"),
];
pub(crate) const OUTCOMES: [(&str, &str); 3] = [
    ("independent", "独立完成"),
    ("hinted", "提示后完成"),
    ("again", "还需再练"),
];
pub(crate) fn label(options: &[(&str, &'static str)], key: &str) -> &'static str {
    options
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, title)| *title)
        .unwrap_or("按原计划")
}
fn day_label(date: NaiveDate) -> (String, &'static str) {
    (
        format!("{}月{}日", date.month(), date.day()),
        ["周一", "周二", "周三", "周四", "周五", "周六", "周日"]
            [date.weekday().num_days_from_monday() as usize],
    )
}
fn project(
    today: NaiveDate,
    saved: &mut Value,
    records: &Value,
    confirmed: Option<&str>,
) -> Result<Value> {
    let date = today.to_string();
    if saved.is_null() {
        let start = rows(records)
            .iter()
            .map(|r| field(r, "date"))
            .rev()
            .find(|d| *d <= "2100-12-31" && *d >= "1900-01-01" && *d <= date.as_str())
            .unwrap_or(&date);
        *saved = json!({"revision":0,"snapshot":{"startDate":start,"weekdayMinutes":90,"weekendMinutes":150,"sundayRest":false,"days":{}}});
    }
    let plan = &saved["snapshot"];
    let schedule = run(
        "plan.schedule",
        &json!({"plan":plan,"today":date,"first":date,"last":(today+Span::days(3)).to_string(),"catalog":COURSE["catalog"],"records":records}),
    )?;
    let mut day = schedule[0][1].clone();
    let (short, weekday) = day_label(today);
    let stage = day["stage"].as_u64().unwrap_or(0);
    let mut upcoming: Vec<_> = rows(&schedule)
        .iter()
        .enumerate()
        .skip(1)
        .map(|(i, next)| {
            let d = &next[1];
            let (label, weekday) = day_label(today + Span::days(i as i64));
            let done: Vec<_> = rows(&d["completed"])
                .iter()
                .filter_map(Value::as_u64)
                .map(|i| &records[i as usize]["title"])
                .collect();
            json!({
                "date":next[0],"label":label,"weekday":weekday,
                "started":d["stage"].as_u64().unwrap_or(0)>0,"paused":d["paused"],
                "rest":d["sundayRest"]==true||d["budget"]==0,"tasks":d["tasks"],"done":done
            })
        })
        .collect();
    for task in day["tasks"]
        .as_array_mut()
        .ok_or_else(missing)?
        .iter_mut()
        .chain(
            upcoming
                .iter_mut()
                .flat_map(|d| d["tasks"].as_array_mut().into_iter().flatten()),
        )
    {
        task["subject"] = label(&TRACKS, field(task, "track")).into();
        if field(task, "id").ends_with("-recall") {
            continue;
        }
        if let Some(unit) = rows(&COURSE["catalog"])
            .iter()
            .find(|u| u["id"] == task["id"])
        {
            task["href"] = unit["url"].clone()
        }
    }
    for d in std::iter::once(&mut day).chain(upcoming.iter_mut()) {
        let on = d["date"].as_str().unwrap_or(&date).to_owned();
        for task in d["tasks"].as_array_mut().ok_or_else(missing)? {
            quiz::assign(task, records, &on);
        }
    }
    for item in day["completed"].as_array_mut().ok_or_else(missing)? {
        let r = &records[item.as_u64().ok_or_else(missing)? as usize];
        let result = if field(r, "note").starts_with("AI 批改 · ") {
            quiz::mastery(field(r, "outcome"))
        } else {
            label(&OUTCOMES, field(r, "outcome"))
        };
        *item = json!({"title":r["title"],"id":r["id"],"result":result,
            "recordIndex":*item,"minutes":r["minutes"],"track":r["track"],"assessed":quiz::is_answer(r)})
    }
    let extra = json!({"date":date,"today":date,"started":stage>0,"stage":stage.checked_sub(1).map(|i|&COURSE["stages"][i as usize]),
        "label":format!("{short} · {weekday}"),"upcoming":upcoming,"busy":false,"canRecord":true,"editing":false,
        "button":forms::button(false),"extra":if day["customDone"]==true {Value::Null} else {plan["days"][&date]["extra"].clone()},"justSaved":confirmed});
    day.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    Ok(day)
}
pub(crate) async fn submit_answer(db: &PgPool, owner: i32, body: &Value) -> Result<Value> {
    let (mut saved, records) =
        tokio::try_join!(workspace::load(db, owner), workspace::records(db, owner))?;
    let today = (Utc::now() + Span::hours(8)).date_naive();
    let day = project(today, &mut saved, &records, None)?;
    quiz::answer(&day, body)
}

fn day_icon(day: &Value, key: &str) -> Markup {
    let (name, class) = match key {
        "calendar" | "upcoming" => ("calendar-days", ""),
        "finished" => ("circle-check", ""),
        "trophy" => ("trophy", ""),
        "sunrise" => ("sunrise", ""),
        "play" => ("play", "size-3.5"),
        "pause" => ("pause", "size-3.5"),
        "edit" => ("pencil-line", "size-3.5"),
        "check" => ("check", "mt-0.5 size-4 shrink-0 text-blue-700"),
        "external" => (
            "arrow-up-right",
            "hidden sm:inline size-3.5 align-[-0.125em] text-slate-500",
        ),
        _ => match key
            .strip_prefix("track")
            .and_then(|s| s.parse::<usize>().ok())
            .map(|i| field(&day["tasks"][i], "track"))
        {
            Some("algorithm") => ("network", "size-4 text-violet-600"),
            Some("backend") => ("braces", "size-4 text-sky-600"),
            Some("hardware") => ("cpu", "size-4 text-emerald-600"),
            Some("project") => ("layers", "size-4 text-amber-600"),
            Some("ai") => ("sparkles", "size-4 text-indigo-600"),
            _ => ("list-todo", "size-4 text-slate-600"),
        },
    };
    icon(name, class)
}
fn tasks(owner: i32, day: &Value, saved: &Value, records: &Value) -> Result<Markup> {
    let date = field(day, "date");
    let content = view("ui.day", day.clone(), |key| {
        if key == "continue" {
            return html! {
                @let recommended = day["suggestion"].is_object();
                @if recommended { (lessons::suggestion(&day["suggestion"])) }
                div data-continue {
                    a href="/study?more=all" {(if recommended {"自选其他内容"} else {"继续学习 →"})}
                    @if !recommended {small {"自选课程和练习，不限时长和数量"}}
                    a href="/study?more=free" {"自由记录"}
                }
            };
        }
        if let Some(i) = key
            .strip_prefix("completed-")
            .and_then(|i| i.parse::<usize>().ok())
            && let Some(index) = day["completed"][i]["recordIndex"].as_u64()
        {
            return quiz::feedback(day, &records[index as usize]);
        }
        day_icon(day, key)
    })?;
    let state = json!({"owner":owner,"date":date,"saved":saved,"tasks":day["tasks"],"upcoming":day["upcoming"],"paused":day["paused"],"completed":day["completed"]});
    Ok(html! {
        p id="study-status" role="status" class="sr-only"{}
        (lessons::nav(date, records))
        (content)
        (guides::library(field(day,"selectedGuide")))
        div id="study-support" hidden data-state=(state.to_string()){
            (forms::edit(&saved["snapshot"]["days"][date]))
            @for (i,t) in rows(&day["tasks"]).iter().enumerate(){
                (forms::record(i,t,date,None))
            }
            @for preview in rows(&day["upcoming"]){
                @for (i,t) in rows(&preview["tasks"]).iter().enumerate(){
                    @if !field(t,"id").ends_with("-recall") {
                        (forms::record(i,t,date,Some(field(preview,"date"))))
                    }
                }
            }
            (forms::history(records,date))
        }
    })
}
pub async fn page(
    Extension(auth): Extension<Auth>,
    headers: HeaderMap,
    axum::extract::Query(mut params): axum::extract::Query<
        std::collections::HashMap<String, String>,
    >,
) -> Result<Response> {
    let c = auth.config()?;
    let owner = match c.actor(&headers).await {
        Ok(actor) if actor.admin => actor.id,
        Ok(_) | Err(Failure(StatusCode::UNAUTHORIZED, _)) => {
            return Ok(Redirect::temporary("/admin/login?from=study").into_response());
        }
        Err(e) => return Err(e),
    };
    if let Some(base) = params.get("source") {
        return lessons::source(base);
    }
    let (mut saved, records) = tokio::try_join!(
        workspace::load(&c.db, owner),
        workspace::records(&c.db, owner)
    )?;
    let confirmed = headers
        .get("x-study-confirmed")
        .and_then(|v| v.to_str().ok());
    let mut day = project(
        (Utc::now() + Span::hours(8)).date_naive(),
        &mut saved,
        &records,
        confirmed,
    )?;
    if let Some(id) = params.get("project").filter(|id| guides::has(id)) {
        day["selectedGuide"] = json!(id);
    }
    let content = if let Some(id) = params.get("more") {
        lessons::more(owner, &day, &records, id)?
    } else if let Some(base) = params.get("exam").or_else(|| params.get("lesson")) {
        lessons::page(
            owner,
            &day,
            &records,
            base,
            params.contains_key("exam"),
            params.get("n").map(String::as_str).unwrap_or("1"),
        )?
    } else {
        tasks(owner, &day, &saved, &records)?
    };
    let current = match params.get("view").map(String::as_str) {
        Some(v @ ("bank" | "practice" | "mistakes")) => v.to_owned(),
        _ => "home".to_string(),
    };
    let questions = if current != "home" {
        params.insert("mode".into(), current.clone());
        crate::library::pages::question_panel(c, owner, false, &params).await?
    } else {
        layout::empty()
    };
    let nav = view(
        "ui.learning",
        json!({"current":current,"last":if current=="home"{"practice"}else{&current}}),
        |key| {
            icon(
                match key {
                    "home" => "calendar-days",
                    "notes" => "notebook-text",
                    _ => "pencil-line",
                },
                "",
            )
        },
    )?;
    let classes: serde_json::Map<String, Value> = [
        "bar",
        "shell",
        "brand",
        "utilities",
        "content",
        "tasks",
        "notesFrame",
    ]
    .into_iter()
    .map(|k| (k.into(), k.into()))
    .collect();
    let desk = view(
        "ui.desk",
        json!({"classes":classes,"current":current,"ready":true,"seen":[current]}),
        |key| match key {
            "logo" => icon("mountain", ""),
            "historyIcon" => icon("history", ""),
            "back" => icon("arrow-left", ""),
            "navigation" => nav.clone(),
            "tasks" => content.clone(),
            "questions" => questions.clone(),
            _ => layout::empty(),
        },
    )?;
    let mut r = layout::page("/study", "知屿 · 学习工作台", desk)?.into_response();
    r.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project_on(date: &str, plan: &mut Value, records: &Value) -> Value {
        project(date.parse().unwrap(), plan, records, None).unwrap_or_else(|e| panic!("{}", e.1))
    }

    #[test]
    fn finished_day_keeps_clickable_records_above_forecast() {
        let mut plan = json!({"snapshot":{"startDate":"2026-11-01","weekdayMinutes":90,
            "weekendMinutes":150,"sundayRest":false,"days":{}}});
        let mut records = vec![];
        for (i, (id, outcome, minutes)) in [
            ("lc-240", "independent", 15),
            ("lc-160", "independent", 15),
            ("java-7-recall", "independent", 30),
            ("lc-48", "hinted", 15),
            ("lc-234", "again", 15),
        ]
        .iter()
        .enumerate()
        {
            let unit = rows(&COURSE["catalog"])
                .iter()
                .find(|u| u["id"] == *id)
                .unwrap();
            records.push(
                json!({"id":format!("web:{i}"),"recordedAt":i+1,"date":"2026-12-30",
                "title":unit["title"],"track":unit["track"],"outcome":outcome,"minutes":minutes,
                "note":if i==4 {"反转后半段，再逐一比较。"}else{""}}),
            );
        }
        let records = json!(records);
        let day = project_on("2026-12-30", &mut plan, &records);
        let html = tasks(1, &day, &plan, &records)
            .unwrap_or_else(|e| panic!("{}", e.1))
            .into_string();
        assert!(html.contains("已完成 5 / 5 项") && html.contains("已学 90 分钟"));
        let (today, future) = html.split_once("data-upcoming").unwrap();
        assert_eq!(today.matches("data-task-row").count(), 5);
        assert!(
            today.contains("反转后半段") && today.contains("leetcode.cn/problems/rotate-image/")
        );
        assert!(future.contains("data-task-row") && future.contains("early/"));
    }

    #[test]
    fn suggestions_rotate_only_after_saving_and_leave_completion_intact() {
        let date = "2026-12-30";
        let mut plan = json!({"snapshot":{"startDate":date,"weekdayMinutes":30,
            "weekendMinutes":30,"sundayRest":false,"days":{}}});
        let mut records = json!([]);
        let initial = project_on(date, &mut plan, &records);
        assert!(initial["suggestion"].is_null());
        let mut next = initial["tasks"][0].clone();
        assert_eq!(next["id"], "lc-1");
        for (i, id) in ["java-28-read", "java-1-read", "project-1"]
            .iter()
            .enumerate()
        {
            records
                .as_array_mut()
                .unwrap()
                .push(json!({"date":date,"recordedAt":i+1,
                "id":format!("web:{i}"),"title":next["title"],"track":next["track"],
                "outcome":"independent","minutes":next["minutes"]}));
            let day = project_on(date, &mut plan, &records);
            assert_eq!(day, project_on(date, &mut plan, &records));
            assert_eq!(day["suggestion"]["id"], *id);
            assert!(rows(&day["tasks"]).is_empty());
            assert_eq!(rows(&day["completed"]).len(), i + 1);
            let tomorrow = rows(&day["upcoming"][0]["tasks"]);
            assert_eq!(
                tomorrow.iter().filter(|t| t["review"] == true).count(),
                i + 1
            );
            assert!(
                !tomorrow
                    .iter()
                    .any(|t| t["id"] == next["id"] && t["review"] != true)
            );
            if i > 0 {
                assert!(tomorrow.iter().any(|t| t["id"] == "java-28-recall"));
            }
            next = day["suggestion"].clone();
        }
        plan["snapshot"]["days"][date] = json!({"mode":"normal","focus":"algorithm"});
        let focused = project_on(date, &mut plan, &records);
        assert_eq!(focused["suggestion"]["track"], "algorithm");
        assert_ne!(focused["suggestion"]["id"], "lc-1");
        plan["snapshot"]["days"][date]["mode"] = json!("rest");
        assert!(project_on(date, &mut plan, &records)["suggestion"].is_null());
        plan["snapshot"]["days"][date]["mode"] = json!("normal");
        plan["snapshot"]["pauses"][date] = json!([]);
        assert!(project_on(date, &mut plan, &records)["suggestion"].is_null());
    }

    #[test]
    fn all_forecast_days_credit_today_and_only_consume_the_selected_slot() {
        let mut plan = json!({"snapshot":{"startDate":"2026-12-29","weekdayMinutes":90,
            "weekendMinutes":90,"sundayRest":false,"days":{}}});
        let dates = ["2026-12-30", "2026-12-31", "2027-01-01"];
        for date in dates {
            plan["snapshot"]["days"][date] = json!({"focus":"balanced","mode":"normal",
                "extra":{"title":"整理资料","minutes":30}});
        }
        let initial = project_on("2026-12-29", &mut plan, &json!([]));
        let markup = tasks(1, &initial, &plan, &json!([]))
            .unwrap_or_else(|e| panic!("{}", e.1))
            .into_string();
        for (index, date) in dates.into_iter().enumerate() {
            let pending = rows(&initial["upcoming"][index]["tasks"]);
            assert!(pending.iter().any(|t| t["id"] == "custom"));
            assert!(pending.iter().any(|t| t["href"].is_string()));
            for i in 0..pending.len() {
                assert_eq!(
                    markup
                        .matches(&format!(r#"data-action="early/{i}/{date}""#))
                        .count(),
                    1
                );
                assert_eq!(
                    markup.matches(&format!(r#"id="early-{i}-{date}""#)).count(),
                    1
                );
            }

            let form = markup
                .split_once(&format!(r#"id="early-0-{date}""#))
                .unwrap()
                .1
                .split_once("</form>")
                .unwrap()
                .0;
            assert!(
                form.contains(r#"name="date" type="date" readonly"#)
                    && form.contains(r#"value="2026-12-29""#)
            );
            assert!(form.contains(&format!(r#"name="planned" value="{date}""#)));
            let records = json!([{"id":format!("web:early_{date}_abc"),"recordedAt":1,"date":"2026-12-29","title":"整理资料","track":"other","outcome":"independent","minutes":30}]);
            let now = project_on("2026-12-29", &mut plan, &records);
            assert_eq!(now["spent"], 30);
            assert_eq!(now["completed"][0]["title"], "整理资料");
            assert!(
                rows(&now["tasks"])
                    .iter()
                    .map(|t| t["minutes"].as_u64().unwrap())
                    .sum::<u64>()
                    <= 60
            );
            for (i, day) in rows(&now["upcoming"]).iter().enumerate() {
                assert_eq!(
                    rows(&day["tasks"]).iter().any(|t| t["id"] == "custom"),
                    i != index
                );
                assert!(rows(&day["done"]).is_empty());
            }
            let next = project_on(date, &mut plan, &records);
            assert_eq!(next["spent"], 0);
            assert!(next["extra"].is_null());
            assert!(rows(&next["completed"]).is_empty());
            assert!(rows(&next["tasks"]).iter().all(|t| t["id"] != "custom"));
        }
    }

    #[test]
    fn agent_practice_rotates_and_recognizes_the_submitted_question() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        let mut seen = std::collections::HashSet::new();
        for offset in 0..37 {
            let on = (date + Span::days(offset)).to_string();
            let html = lessons::nav(&on, &json!([])).into_string();
            let url = html
                .split_once("开始作答")
                .unwrap()
                .0
                .rsplit_once("href=")
                .unwrap()
                .1;
            assert!(seen.insert(url.to_string()));
            let id = url
                .split_once("exam=")
                .unwrap()
                .1
                .split('&')
                .next()
                .unwrap();
            let n = url
                .split_once("n=")
                .unwrap()
                .1
                .split('"')
                .next()
                .unwrap()
                .parse::<usize>()
                .unwrap();
            let task = lessons::exam(&format!("{id}-recall"), n - 1).ok().unwrap();
            let row = json!({"date":on,"title":task["title"],"review":true,"note":format!("题目：{}\n我的回答：\n答",field(&task,"question"))});
            let done = lessons::nav(&on, &json!([row])).into_string();
            assert!(done.contains("今天已作答") && !done.contains("开始作答"));
        }
    }

    #[test]
    fn agent_loop_lesson_then_blind_test_then_review() {
        let mut plan = json!({"snapshot":{"startDate":"2026-12-29","weekdayMinutes":10,
        "weekendMinutes":10,"sundayRest":false,"days":{
            "2026-12-29":{"focus":"ai","mode":"normal","minutes":30}
        }}});
        let first = project_on("2026-12-29", &mut plan, &json!([]));
        let lesson = &first["tasks"][0];
        assert_eq!(lesson["id"], "java-28-read");
        let html = forms::record(0, lesson, "2026-12-29", None).into_string();
        assert!(html.contains("class AgentLoop") && html.contains("完成学习"));
        assert!(!html.contains("提交回答"));
        let mut records = json!([{"id":"web:read","recordedAt":1,"date":"2026-12-29","title":lesson["title"],"track":"ai","outcome":"independent","minutes":30}]);
        let same = project_on("2026-12-29", &mut plan, &records);
        assert!(rows(&same["tasks"]).is_empty());
        assert_eq!(same["upcoming"][0]["tasks"][0]["id"], "java-28-recall");
        let forecast = tasks(1, &same, &plan, &records)
            .unwrap_or_else(|e| panic!("{}", e.1))
            .into_string();
        assert!(
            forecast.contains("预览题目")
                && forecast.contains("用 Java 手写")
                && forecast.contains("提前作答")
                && !forecast.contains("early/0/2026-12-30")
                && !forecast.contains("early-0-2026-12-30")
        );
        let today = project_on("2026-12-30", &mut plan, &records);
        let test = &today["tasks"][0];
        assert_eq!(test["id"], "java-28-recall");
        assert!(test["href"].is_null());
        let html = tasks(1, &today, &plan, &records)
            .unwrap_or_else(|e| panic!("{}", e.1))
            .into_string();
        assert!(
            html.contains("提交回答")
                && html.contains("用 Java 手写")
                && !html.contains("class AgentLoop")
        );
        let mut body = json!({"unit":test["id"],"variant":0,"entry":{"id":"web:reply","date":"2026-12-30","minutes":8,"note":"   "}});
        assert!(quiz::answer(&today, &body).is_err());
        body["entry"]["note"] = "for (int i=0; i<5; i++) { /* <script> */ }".into();
        assert!(quiz::answer(&same, &body).is_err());
        body["variant"] = 1.into();
        assert!(quiz::answer(&today, &body).is_err());
        body["variant"] = 0.into();
        let payload = quiz::answer(&today, &body).unwrap_or_else(|e| panic!("{}", e.1));
        let write = run(
            "api.begin",
            &json!({"op":"study.records.write","actor":1,"body":payload}),
        )
        .unwrap_or_else(|e| panic!("{}", e.1));
        assert_eq!(write["calls"][0][0], "insertStudyRecords");
        let row = &write["calls"][0][1][1][0];
        assert_eq!(row["review"], true);
        assert_eq!(row["outcome"], "again");
        let note = field(row, "note");
        assert!(
            note.contains(field(test, "question")) && note.contains(field(&body["entry"], "note"))
        );
        records.as_array_mut().unwrap().push(row.clone());
        let mut after = project_on("2026-12-30", &mut plan, &records);
        after["justSaved"] = row["id"].clone();
        let feedback = tasks(1, &after, &plan, &records)
            .unwrap_or_else(|e| panic!("{}", e.1))
            .into_string();
        assert!(
            feedback.contains("answer-feedback")
                && feedback.contains("class AgentLoop")
                && !feedback.contains("<script>")
        );
        assert!(quiz::answer(&after, &body).is_err());
        assert_eq!(after["upcoming"][0]["tasks"][0]["variant"], 1);
        let next = project_on("2026-12-31", &mut plan, &records);
        assert_eq!(next["tasks"][0]["variant"], 1);
        assert_ne!(next["tasks"][0]["question"], test["question"]);
    }

    #[test]
    fn every_due_exam_can_be_submitted_after_the_daily_budget_is_spent() {
        let mut plan = json!({"snapshot":{"startDate":"2026-12-29","weekdayMinutes":15,"weekendMinutes":15,"sundayRest":false,"days":{}}});
        let mut records = json!([
            {"id":"web:agent","recordedAt":1,"date":"2026-12-29","title":"手写 Agent Loop：模型与工具调用 · 理解","track":"ai","outcome":"independent","minutes":30},
            {"id":"web:java","recordedAt":2,"date":"2026-12-30","title":"线程安全与竞态条件 · 理解","track":"backend","outcome":"independent","minutes":30},
            {"id":"web:extra","recordedAt":3,"date":"2026-12-31","title":"已做的练习","track":"other","outcome":"independent","minutes":25}
        ]);
        let date = "2026-12-31";
        for (i, id) in ["java-28-recall", "java-7-recall"].iter().enumerate() {
            let day = project_on(date, &mut plan, &records);
            assert_eq!(day["dueCount"], 2 - i);
            assert!(day["suggestion"].is_null());
            assert_eq!(day["tasks"][0]["id"], *id);
            let html = tasks(1, &day, &plan, &records)
                .unwrap_or_else(|e| panic!("{}", e.1))
                .into_string();
            let today = html.split_once("data-upcoming").unwrap().0;
            assert_eq!(today.matches("开始自测 ").count(), 2 - i);
            assert!(today.contains(&format!("到期复习 {} 项", 2 - i)));
            assert!(!today.contains("今日任务全部完成"));
            let body = json!({"unit":id,"variant":0,"entry":{"id":format!("web:answer{i}"),"date":date,"minutes":15,"note":"独立回答"}});
            let answer = quiz::answer(&day, &body).unwrap_or_else(|e| panic!("{}", e.1));
            records
                .as_array_mut()
                .unwrap()
                .push(answer["entry"].clone());
        }
        let done = project_on(date, &mut plan, &records);
        assert_eq!(done["spent"], 55);
        assert_eq!(done["dueCount"], 0);
        assert!(done["suggestion"].is_object());
        assert!(rows(&done["tasks"]).is_empty());
        // Both ungraded attempts are due for another try tomorrow.
        assert_eq!(rows(&done["upcoming"][0]["tasks"]).len(), 2);
    }

    #[test]
    fn same_day_exam_uses_weakest_result_once() {
        let mut plan = json!({"snapshot":{"startDate":"2026-12-01","weekdayMinutes":60,"weekendMinutes":60,"sundayRest":false,"days":{}}});
        for (a, b, expected) in [
            ("independent", "independent", "2026-12-04"),
            ("again", "independent", "2026-12-02"),
            ("independent", "hinted", "2026-12-03"),
        ] {
            let records:Vec<_>=[a,b].iter().enumerate().map(|(i,outcome)|json!({"date":"2026-12-01","id":format!("web:{i}"),"recordedAt":i,"title":"手写 Agent Loop：模型与工具调用 · 自测","minutes":10,"track":"ai","outcome":outcome})).collect();
            let day = project_on("2026-12-01", &mut plan, &json!(records));
            assert_eq!(day["quizDue"]["java-28-recall"], expected);
            assert_eq!(day["spent"], 20);
            let next = project_on(expected, &mut plan, &json!(records));
            assert_eq!(next["tasks"][0]["id"], "java-28-recall");
        }
    }

    #[test]
    fn quiz_spacing_tracks_mastery_and_resets_on_a_miss() {
        let mut plan = json!({"snapshot":{"startDate":"2026-12-01","weekdayMinutes":15,"weekendMinutes":15,"sundayRest":false,"days":{}}});
        let mut records = json!([]);
        let mut date = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        for (outcome, gap) in [
            ("independent", 3),
            ("independent", 7),
            ("independent", 21),
            ("independent", 30),
            ("hinted", 2),
            ("independent", 3),
            ("again", 1),
        ] {
            records.as_array_mut().unwrap().push(json!({"id":"web:quiz","title":"集合选型：List、Set、Map · 自测","track":"backend","date":date.to_string(),"recordedAt":1,"outcome":outcome,"minutes":15}));
            let next = date + Span::days(gap);
            let day = project_on(&date.to_string(), &mut plan, &records);
            assert_eq!(day["quizDue"]["java-1-recall"], next.to_string());
            let before = project_on(&(next - Span::days(1)).to_string(), &mut plan, &records);
            assert!(
                rows(&before["tasks"])
                    .iter()
                    .all(|t| t["id"] != "java-1-recall")
            );
            let due = project_on(&next.to_string(), &mut plan, &records);
            assert_eq!(due["tasks"][0]["id"], "java-1-recall");
            date = next;
        }
    }

    #[test]
    fn article_quizzes_follow_real_reads_and_preserve_legacy_progress() {
        let mut plan = json!({"snapshot":{"startDate":"2026-12-01","weekdayMinutes":90,"weekendMinutes":90,"sundayRest":false,"days":{},
            "pauses":{"2026-12-28":[{"id":"java-1-lab","title":"旧验证","minutes":15}]}}});
        let empty = project_on("2026-12-29", &mut plan, &json!([]));
        for day in std::iter::once(&empty).chain(rows(&empty["upcoming"])) {
            assert!(
                rows(&day["tasks"])
                    .iter()
                    .all(|t| !field(t, "id").ends_with("-lab")
                        && !field(t, "id").ends_with("-recall"))
            );
        }
        let quizzes: Vec<_> = rows(&COURSE["catalog"])
            .iter()
            .filter(|t| field(t, "id").ends_with("-recall"))
            .collect();
        assert_eq!(quizzes.len(), 36);
        for t in quizzes {
            let chapter = &quiz::LESSONS[field(t, "id")];
            assert!(!field(chapter, "lesson").is_empty());
            assert!(field(chapter, "code").contains("public static void main"));
            for key in ["scenario", "filename", "output", "experiment", "check"] {
                assert!(!field(chapter, key).is_empty());
            }
            assert!(rows(&chapter["flow"]).len() >= 3);
            assert!(
                rows(&chapter["flow"])
                    .iter()
                    .all(|step| rows(step).len() == 3)
            );
            let bank = rows(&chapter["questions"]);
            assert!(bank.len() >= 2);
            for pair in bank {
                assert_eq!(rows(pair).len(), 2);
                assert!(
                    rows(pair)
                        .iter()
                        .all(|s| s.as_str().is_some_and(|v| !v.is_empty()))
                );
                assert!(pair[0].as_str().unwrap().encode_utf16().count() <= 450);
            }
        }
        let mut records = json!([{"id":"web:read","recordedAt":1,"date":"2026-12-29","title":"集合选型：List、Set、Map · 理解","track":"backend","outcome":"again","minutes":30}]);
        let has_quiz = |d: &Value| rows(&d["tasks"]).iter().any(|t| t["id"] == "java-1-recall");
        assert!(!has_quiz(
            &project_on("2026-12-29", &mut plan, &records)["upcoming"][0]
        ));
        records[0]["outcome"] = "hinted".into();
        let read = project_on("2026-12-29", &mut plan, &records);
        assert!(!has_quiz(&read));
        assert!(has_quiz(&read["upcoming"][0]));
        records.as_array_mut().unwrap().push(json!({"id":"web:old","date":"2026-12-30","recordedAt":2,"title":"集合选型：List、Set、Map · 复述","track":"backend","outcome":"independent","minutes":30}));
        let next = project_on("2026-12-30", &mut plan, &records);
        assert!(!has_quiz(&next));
        assert!(
            rows(&next["upcoming"][0]["tasks"])
                .iter()
                .any(|t| t["id"] == "java-1-recall" && t["review"] == true)
        );
    }
}
