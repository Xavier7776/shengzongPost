use super::*;
use crate::layout::icon;
use chrono::{NaiveDate, Timelike};
use maud::html;
use std::collections::BTreeMap;

pub(super) fn historical(v: &Value) -> bool {
    v["version"] == 1
        && v["date"] == "2026-10-10"
        && fingerprint(v) == "7c56c69cdcb610768bca28e873f4e3b2478c66854151c02af71d8d5469a9b4d2"
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    Ok,
    Historical,
    Link,
    Invalid,
    Metadata,
    Drift,
    Draft,
    Pending,
    Missing,
    Waiting,
    Early,
    Unknown,
    Duplicate,
}
impl State {
    fn label(self) -> &'static str {
        match self {
            Self::Ok => "已存在且合规",
            Self::Historical => "历史兼容（未完全合规）",
            Self::Link => "日期、Slug 或文章与专刊关联异常",
            Self::Invalid => "结构校验失败",
            Self::Metadata => "结构元数据不一致",
            Self::Drift => "正文与结构数据不一致",
            Self::Draft => "未公开",
            Self::Pending => "公网待刷新",
            Self::Missing => "尚未见刊",
            Self::Waiting => "出版宽限期至 09:30",
            Self::Early => "未到 08:30",
            Self::Unknown => "出版期望未知",
            Self::Duplicate => "日期重复",
        }
    }
    fn code(self) -> &'static str {
        match self {
            Self::Drift => "drift",
            Self::Draft => "draft",
            Self::Pending => "public_pending",
            Self::Missing => "missing",
            _ => "invalid",
        }
    }
    fn alert(self) -> bool {
        !matches!(
            self,
            Self::Ok | Self::Historical | Self::Waiting | Self::Early | Self::Unknown
        )
    }
}
fn check(r: &Value) -> State {
    let v = &r["document"];
    if r["post_id"].is_null()
        || r["id"] != r["post_id"]
        || r["status"] != "published"
        || r["slug"] != format!("daily-learn-{}", field(r, "date"))
    {
        return State::Link;
    }
    if r["published"] != true {
        return State::Draft;
    }
    let old = historical(v);
    if !old && validate(v).is_none() {
        return State::Invalid;
    }
    if ["date", "title", "topic"].iter().any(|k| r[*k] != v[*k]) {
        return State::Metadata;
    }
    if r["content"] != body(v) {
        return State::Drift;
    }
    if old { State::Historical } else { State::Ok }
}
fn absent(date: NaiveDate, today: NaiveDate, minute: u32) -> State {
    if date < NaiveDate::from_ymd_opt(2026, 10, 9).unwrap() {
        State::Unknown
    } else if date == today && minute < 510 {
        State::Early
    } else if date == today && minute < 570 {
        State::Waiting
    } else {
        State::Missing
    }
}
pub(crate) async fn page(c: &session::Config) -> Result<Response> {
    let result=sqlx::query_scalar::<_,Value>("SELECT to_jsonb(d) FROM (SELECT p.id,l.post_id,p.slug,p.title,p.published,p.content,coalesce(l.edition_date::text,substring(p.slug from '^daily-learn-([0-9]{4}-[0-9]{2}-[0-9]{2})$')) as date,l.topic,l.document,l.status FROM learn_editions l FULL JOIN posts p ON p.id=l.post_id WHERE l.post_id IS NOT NULL OR p.slug LIKE 'daily-learn-%' ORDER BY date DESC NULLS LAST LIMIT 60) d").fetch_all(&c.db).await;
    let observed = result.is_ok();
    let editions = result.unwrap_or_default();
    let now = Utc::now() + chrono::Duration::hours(8);
    let today = now.date_naive();
    let minute = now.hour() * 60 + now.minute();
    let mut days = BTreeMap::new();
    let started = std::time::Instant::now();
    let checked = editions.iter().map(check).collect::<Vec<_>>();
    let duration = started.elapsed().as_millis();
    for (r, &state) in editions.iter().zip(&checked) {
        if let Ok(date) = field(r, "date").parse::<NaiveDate>()
            && days.insert(date, state).is_some()
        {
            days.insert(date, State::Duplicate);
        }
    }
    let latest = days
        .iter()
        .rev()
        .find(|(_, s)| **s == State::Ok)
        .map(|(d, _)| *d);
    let mut streak = 0;
    let mut public = "未核实";
    if let Some(date) = latest {
        while days.get(&(date - chrono::Duration::days(streak))) == Some(&State::Ok) {
            streak += 1
        }
        if let Some(row) = editions.iter().find(|r| r["date"] == date.to_string()) {
            let mut probe = json!({"slug":row["slug"],"fingerprint":fingerprint(&row["document"])});
            visibility(c, &mut probe).await;
            public = if probe["publicStatus"] == "public_ready" {
                "公网可读"
            } else {
                days.insert(date, State::Pending);
                "公网待刷新"
            };
        }
    }
    let calendar = (0..30)
        .map(|n| {
            let date = today - chrono::Duration::days(n);
            let state = days
                .get(&date)
                .copied()
                .unwrap_or_else(|| absent(date, today, minute));
            (date, state)
        })
        .collect::<Vec<_>>();
    let title = "出版状态与内容一致性";
    Ok(layout::page("/admin/learn",title,html!{

 main class="min-h-screen bg-[#FAFAF8] px-5 pb-20 pt-28 sm:px-8"{div class="mx-auto max-w-6xl"{
 a href="/admin" class="mb-7 inline-flex items-center gap-2 text-sm text-gray-500 hover:text-blue-600"{(icon("arrow-left","h-4 w-4"))"返回管理后台"}
 div class="mb-8 flex flex-wrap items-start justify-between gap-3"{div{div class="mb-2 flex items-center gap-2 text-sm font-semibold text-blue-700"{(icon("book-open","h-4 w-4"))"AI 技术精读"}
 h1 class="text-3xl font-black tracking-tight text-gray-900"{(title)}
 p class="mt-3 text-sm leading-7 text-gray-500"{"只读检查最近 60 期：文章是否公开、是否符合结构化文档 Schema、 是否与阅读器预期正文一致。此页面不调用模型，也不自动修改文章。"}}
 a href="/admin/learn/archive" class="inline-flex items-center gap-2 rounded-lg border bg-white px-4 py-2 text-sm font-semibold text-gray-700 hover:border-blue-300"{"查看历史目录"(icon("external-link","h-4 w-4"))}}
 @if !observed{p role="alert"{"数据库观察失败，不能判定缺刊。"}}@else{
 aside id="learn-reminders" hidden role="alert" class="mb-6 rounded-xl border border-amber-200 bg-amber-50 p-4 text-sm leading-7 text-amber-900"{
 strong{"出版巡检提醒"}
 ul class="list-disc pl-5"{@for (d,s) in &calendar{@if s.alert(){li data-audit-key=(format!("{d}:{}",s.code())){(d.to_string())"：" (s.label())}}}}
 p class="mt-2 text-xs"{"同一浏览器内同类提醒冷却 24 小时；完整状态仍见日历。任务运行状态未知，不发送邮件。"}}
 @let public_label=if public=="未核实"{"unknown"}else{public};
 p class="mb-5 text-xs leading-6 text-gray-500"{"数据库：已观察 · 检查时间 "(now.format("%Y/%-m/%-d %H:%M:%S").to_string())" 北京时间 · 结构检查 "(duration)"ms · 任务历史：unknown（无独立审计） · 公网：" (public_label)}
 @let valid=checked.iter().filter(|s|**s==State::Ok).count();
 @let historical=checked.iter().filter(|s|**s==State::Historical).count();
 @let errors=checked.len()-valid-historical;
 div class="mb-9 grid gap-3 sm:grid-cols-3"{
 div class="rounded-2xl border bg-white p-5"{p class="text-xs font-semibold text-gray-500"{"今日（北京时间 "(today.to_string())"）"}
 p class=(if calendar[0].1==State::Ok{"mt-2 text-lg font-bold text-emerald-700"}else{"mt-2 text-lg font-bold text-amber-700"}){(calendar[0].1.label())}}
 div class="rounded-2xl border bg-white p-5"{p class="text-xs font-semibold text-gray-500"{"最近 60 期中完全合规"}p class="mt-2 text-2xl font-black text-emerald-700"{(valid)}p class="mt-2 text-xs leading-6 text-amber-700"{"历史兼容（未计入完全合规）：" (historical)" 期"}}
 div class="rounded-2xl border bg-white p-5"{p class="text-xs font-semibold text-gray-500"{"存在结构或正文不一致"}p class=(if errors==0{"mt-2 text-2xl font-black text-gray-900"}else{"mt-2 text-2xl font-black text-red-700"}){(errors)}}}
 section class="mb-9 rounded-2xl border bg-white p-5"{h2 class="font-bold"{"最近 7 / 30 天出版日历"}
 p class="mt-2 text-sm leading-7 text-gray-500"{"最近一次内容合规日期：" (latest.map(|d|d.to_string()).unwrap_or_else(||"未知".into()))" · 至该日连续出版：" (streak)" 天。2026-10-09 起确认应每日出版；此前期望未知。08:30 前未到窗口，宽限至 09:30。只有最近一次合规刊物执行公网 GET，其余公网状态未知。"}
 @for n in [7,30]{details class="mt-4" open[n==7]{summary class="cursor-pointer text-sm font-semibold"{(if n==7{"最近 7 天"}else{"展开完整 30 天"})}
 ul class="mt-3 space-y-2 text-sm"{@for (d,state) in calendar.iter().take(n){
 @let visibility=if Some(*d)==latest{public_label}else{"unknown"};
 @if n==7{li class="flex flex-wrap justify-between gap-2 border-b pb-2"{time{(d.to_string())}span{(state.label())" · 任务 unknown · 公网 "(visibility)}}}
 @else{li{(d.to_string())" · "(state.label())" · 任务 unknown · 公网 "(visibility)}}}}}}
 }
 @if editions.is_empty(){p class="rounded-xl border bg-white p-6 text-sm text-gray-500"{"尚无技术精读专刊记录。"}}
 @for (r,s) in editions.iter().zip(checked){
 article class="p-5 rounded-xl border mb-3"{
 small{(field(r,"date"))" · "(field(r,"topic"))" · "(s.label())}
 h2 class="font-bold my-2"{(field(r,"title"))}
 @if s==State::Drift{p{"阅读器保留现有正文。"}}@if s==State::Historical{p{"仅允许已核实指纹的旧版文章只读展示，不计入合规统计。"}}
 @if let Some(slug)=r["slug"].as_str(){a class="text-blue-600" href=(format!("/admin/edit/{}",layout::segment(slug))){"检查文章"} @if r["published"]==true{a class="ml-4 text-blue-600" href=(format!("/blog/{}",layout::segment(slug))){"阅读原文"}}}
 }}
 p class="mt-7 text-xs leading-6 text-gray-500"{"注意：结构校验不等于原始论文事实核验；当日缺少记录可能是尚未到计划发布时间， 也可能是当日生成任务失败，需要结合 ChatGPT 定时任务运行记录判断。"}
 }
 }}
 })?.into_response())
}
#[test]
fn gates() {
    let date = NaiveDate::from_ymd_opt(2026, 12, 29).unwrap();
    assert_eq!(absent(date, date, 509), State::Early);
    assert_eq!(absent(date, date, 510), State::Waiting);
    assert_eq!(absent(date, date, 570), State::Missing);
    let v = example();
    let mut r = json!({"document":v,"content":body(&v),"post_id":1,"id":1,"title":v["title"],"topic":v["topic"],"date":v["date"],"status":"published","slug":slug(&v),"published":true});
    assert_eq!(check(&r), State::Ok);
    r["content"] = json!("changed");
    assert_eq!(check(&r), State::Drift);
    r["published"] = json!(false);
    assert_eq!(check(&r), State::Draft);
    r["post_id"] = json!(2);
    assert_eq!(check(&r), State::Link);
}
