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

pub(crate) static COURSE: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("../assets/curriculum.json")).unwrap());
const TRACKS: [(&str, &str); 6] = [
    ("algorithm", "算法题"),
    ("backend", "Java 后端"),
    ("ai", "AI 系统工程"),
    ("project", "项目实践"),
    ("hardware", "嵌入式与硬件"),
    ("other", "其他"),
];
const OUTCOMES: [(&str, &str); 3] = [
    ("independent", "独立完成"),
    ("hinted", "提示后完成"),
    ("again", "还需再练"),
];
fn label(options: &[(&str, &'static str)], key: &str) -> &'static str {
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
    let upcoming:Vec<_>=rows(&schedule).iter().enumerate().skip(1).map(|(i,next)|{
        let d=&next[1];
        let (label,weekday)=day_label(today+Span::days(i as i64));
        json!({"date":next[0],"label":label,"weekday":weekday,"started":d["stage"].as_u64().unwrap_or(0)>0,"paused":d["paused"],"rest":d["sundayRest"]==true||d["budget"]==0,"tasks":d["tasks"]})
    }).collect();
    for task in day["tasks"].as_array_mut().ok_or_else(missing)? {
        task["subject"] = label(&TRACKS, field(task, "track")).into();
        if let Some(unit) = rows(&COURSE["catalog"])
            .iter()
            .find(|u| u["id"] == task["id"])
        {
            task["href"] = unit["url"].clone()
        }
    }
    for item in day["completed"].as_array_mut().ok_or_else(missing)? {
        let r = &records[item.as_u64().ok_or_else(missing)? as usize];
        *item =
            json!({"title":r["title"],"id":r["id"],"result":label(&OUTCOMES,field(r,"outcome"))})
    }
    let extra = json!({"date":date,"today":date,"started":stage>0,"stage":stage.checked_sub(1).map(|i|&COURSE["stages"][i as usize]),
        "label":format!("{short} · {weekday}"),"upcoming":upcoming,"busy":false,"canRecord":true,"editing":false,
        "button":forms::button(false),"extra":plan["days"][&date]["extra"],"justSaved":confirmed});
    day.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    Ok(day)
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
    let content = view("ui.day", day.clone(), |key| day_icon(day, key))?;
    let state = json!({"owner":owner,"date":date,"saved":saved,"tasks":day["tasks"],"paused":day["paused"],"completed":day["completed"]});
    Ok(html! {
        p id="study-status" role="status" class="sr-only"{}
        (content)
        details class="rounded-xl border border-slate-200 bg-white p-4 mt-4" id="study-ai"{
        summary class="cursor-pointer font-semibold"{"AI 计划助手"}
        label class="block mt-3"{"选择日期 " input type="date" id="proposal-date" value=(date);}
        textarea id="proposal-question" placeholder="提问或调整接下来一周的安排" rows="2" maxlength="800" class="mt-3 w-full rounded-lg border p-3"{}
        button data-action="proposal" class=(forms::button(false)){"生成建议"}
        p id="proposal-info" class="text-sm whitespace-pre-wrap mt-3" aria-live="polite"{}
        button data-action="accept-plan" hidden class=(forms::button(false)){"应用调整"}
        }
        div id="study-support" hidden data-state=(state.to_string()){
            (forms::edit(&saved["snapshot"]["days"][date]))
            @for (i,t) in rows(&day["tasks"]).iter().enumerate(){
                (forms::record(i,t,date))
            }
            (forms::history(records))
        }
    })
}
pub async fn page(Extension(auth): Extension<Auth>, headers: HeaderMap) -> Result<Response> {
    let c = auth.config()?;
    let owner = match c.actor(&headers).await {
        Ok(actor) if actor.admin => actor.id,
        Ok(_) | Err(Failure(StatusCode::UNAUTHORIZED, _)) => {
            return Ok(Redirect::temporary("/admin/login?from=study").into_response());
        }
        Err(e) => return Err(e),
    };
    let (mut saved, records) = tokio::try_join!(
        workspace::load(&c.db, owner),
        workspace::records(&c.db, owner)
    )?;
    let confirmed = headers
        .get("x-study-confirmed")
        .and_then(|v| v.to_str().ok());
    let day = project(
        (Utc::now() + Span::hours(8)).date_naive(),
        &mut saved,
        &records,
        confirmed,
    )?;
    let content = tasks(owner, &day, &saved, &records)?;
    let nav = view(
        "ui.learning",
        json!({"current":"home","last":"practice"}),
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
        json!({"classes":classes,"current":"home"}),
        |key| match key {
            "logo" => icon("mountain", ""),
            "historyIcon" => icon("history", ""),
            "back" => icon("arrow-left", ""),
            "navigation" => nav.clone(),
            "tasks" => content.clone(),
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
