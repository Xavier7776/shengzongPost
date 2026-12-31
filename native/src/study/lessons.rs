use super::*;

fn chapters() -> impl Iterator<Item = &'static Value> {
    rows(&COURSE["catalog"])
        .iter()
        .filter(|u| quiz::LESSONS[field(u, "id")].is_object())
}

fn title(task: &Value) -> &str {
    field(task, "title").trim_end_matches(" · 自测")
}

pub(super) fn nav(date: &str, records: &Value) -> Markup {
    let count = chapters().count();
    let total: usize = chapters()
        .map(|u| quiz::questions(field(u, "id")).len())
        .sum();
    // Interleave chapters, starting with the newest questions in each one.
    let mut agent: Vec<_> = chapters()
        .filter(|u| u["ai"] == true)
        .flat_map(|u| {
            let id = field(u, "id");
            quiz::questions(id)
                .iter()
                .enumerate()
                .rev()
                .enumerate()
                .map(move |(round, (i, pair))| (round, id, i + 1, pair))
        })
        .collect();
    agent.sort_by_key(|item| item.0);
    let today = date.parse::<NaiveDate>().expect("projected calendar day");
    let daily = agent.get((today.num_days_from_ce() as usize) % agent.len().max(1));
    html! {
        nav data-courses aria-label="Java 与 Agent" {
            a href="/study?lesson=all" {(icon("notebook-text","size-5"))"课程目录" small {(count)" 课"}}
            a href="/study?exam=all" {(icon("pencil-line","size-5"))"考试题库" small {(total)" 题"}}
        }
        @if let Some(&(_,id,number,pair))=daily {
            @let base=id.trim_end_matches("-recall");
            @let done=rows(records).iter().any(|r| r["date"]==date && quiz::answered(r,pair));
            section data-agent-daily {
                header {
                    strong {"Agent 每日一题"}
                    a href="/study?exam=agent" {"全部 "(agent.len())" 题 →"}
                }
                p {(pair[0].as_str().unwrap_or_default())}
                @if done {
                    small {"今天已作答 · 在今日完成记录中查看批改"}
                } @else {
                    a href=(format!("/study?exam={base}&n={number}")) {"开始作答 →"}
                }
            }
        }
    }
}

fn links(base: &str, lesson: &Value) -> Markup {
    html! {
        div data-questions {
            @for (i,pair) in rows(&lesson["questions"]).iter().enumerate() {
                a href=(format!("/study?exam={base}&n={}",i+1)) {
                    small {"第 "(i+1)" 题"} span {(pair[0].as_str().unwrap_or_default())}
                }
            }
        }
    }
}

pub(super) fn render(base: &str) -> Markup {
    let id = format!("{base}-recall");
    let lesson = &quiz::LESSONS[&id];
    let filename = field(lesson, "filename");
    html! {
        div data-guide=(base) data-chapter {
            p tabindex="-1" data-question {(field(lesson,"scenario"))}
            p {(field(lesson,"lesson"))}
            figure data-flow {
                figcaption {"过程图解"}
                div {
                    @for step in rows(&lesson["flow"]) {
                        span { b {(step[0].as_str().unwrap_or_default())} small {(step[2].as_str().unwrap_or_default())} }
                    }
                }
            }
            ol {
                @for step in rows(&lesson["flow"]) {
                    li {b {(step[0].as_str().unwrap_or_default())} "　" (step[1].as_str().unwrap_or_default())}
                }
            }
            h3 {"运行示例"}
            div data-source {
                a download=(filename) href=(format!("/study?source={base}")) {"下载 "(filename)}
                span {"JDK 17 · 无需第三方依赖"}
            }
            pre data-command {"java "(filename)}
            p data-encoding {"在下载目录执行。若 Windows 终端中文乱码，请用 " code {"java \"-Dfile.encoding=UTF-8\" "(filename)} "。"}
            details {
                summary {"查看完整代码 · "(filename)}
                pre {(field(lesson,"code"))}
            }
            h3 {"预期输出"}
            pre {(field(lesson,"output"))}
            h3 {"动手练习"}
            p {(field(lesson,"experiment"))}
            h3 data-criteria {"验收标准"}
            p {(field(lesson,"check"))}
            h3 data-interview {"章节考试"}
            p {"选一道题独立作答，交卷后查看批改和参考答案。"}
            (links(base, lesson))
        }
    }
}

pub(super) fn source(base: &str) -> Result<Response> {
    let lesson = &quiz::LESSONS[format!("{base}-recall")];
    let code = lesson["code"].as_str().ok_or_else(missing)?;
    let disposition = HeaderValue::from_str(&format!(
        "attachment; filename=\"{}\"",
        field(lesson, "filename")
    ))
    .map_err(|_| missing())?;
    Ok((
        [
            (header::CONTENT_DISPOSITION, disposition),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, no-store"),
            ),
        ],
        format!("{code}\n"),
    )
        .into_response())
}

// Only allow a question from the built-in bank, with the server's title and track.
pub(super) fn exam(id: &str, variant: usize) -> Result<Value> {
    let mut unit = chapters()
        .find(|u| u["id"] == id)
        .ok_or_else(missing)?
        .clone();
    let pair = quiz::questions(id).get(variant).ok_or_else(missing)?;
    unit["question"] = pair[0].clone();
    unit["variant"] = variant.into();
    unit["standalone"] = true.into();
    unit["minutes"] = 15.into();
    if unit["ai"] == true {
        unit["track"] = "ai".into();
    }
    Ok(unit)
}

fn directory(exams: bool, agent_only: bool) -> Markup {
    html! {
        h1 {(if agent_only {"Agent 专项练习"} else if exams {"考试题库"} else {"课程目录"})}
        p {(if exams {"选择题目开始考试。独立作答后提交，AI 会根据你的回答安排复习。"}else{"按章节学习。每课都有过程图解、可下载的 Java 示例和配套考试。"})}
        @for ai in [true,false].into_iter().filter(|ai| *ai || !agent_only){
            h2 {(if ai {"Agent 与 AI 工程"}else{"Java 与后端工程"})}
            @for u in chapters().filter(|u|u["ai"]==ai){
                @let id=field(u,"id");
                @let base=id.trim_end_matches("-recall");
                @if exams {
                    details {
                        summary {(title(u)) small {(quiz::questions(id).len())" 题"}}
                        (links(base,&quiz::LESSONS[id]))
                    }
                } @else {
                    a href=(format!("/study?lesson={base}")) {(title(u)) small {"开始学习 →"}}
                }
            }
        }
    }
}

fn selectable() -> impl Iterator<Item = &'static Value> {
    rows(&COURSE["catalog"])
        .iter()
        .filter(|u| !field(u, "id").ends_with("-recall"))
}

fn study_link(key: &str) -> String {
    if let Some(base) = key.strip_suffix("-read") {
        format!("/study?lesson={base}")
    } else {
        format!("/study?more={key}")
    }
}

pub(super) fn suggestion(unit: &Value) -> Markup {
    let track = field(unit, "track");
    html! {
        a data-suggestion href=(study_link(field(unit, "id"))) {
            span {
                small {"推荐下一项 · "(label(&TRACKS,track))" · 约 "(unit["minutes"])" 分钟"}
                strong {(field(unit, "title").trim_end_matches(" · 理解"))}
            }
            b {(if track == "algorithm" {"开始练习"} else {"开始学习"})" →"}
        }
    }
}

pub(super) fn more(owner: i32, day: &Value, records: &Value, id: &str) -> Result<Markup> {
    let date = field(day, "date");
    let studied: std::collections::HashSet<_> = rows(records)
        .iter()
        .filter(|r| field(r, "date") <= date)
        .map(|r| field(r, "title"))
        .collect();
    let body = if id == "all" {
        html! {
            h1 {"继续学习"}
            p {"每天想学多少都可以。选一项开始，完成后计入今天并更新后续计划。"}
            @for (track,name) in &TRACKS[..5] {
                @let units:Vec<_>=selectable().filter(|u| if u["ai"]==true {*track=="ai"} else {u["track"]==*track}).collect();
                details {
                    summary {(*name) small {(units.len())" 项"}}
                    div data-questions {
                        @for u in units {
                            a href=(study_link(field(u,"id"))) {
                                small {(if studied.contains(field(u,"title")) {"再练习"} else {"开始"})}
                                span {(field(u,"title").trim_end_matches(" · 理解"))}
                            }
                        }
                    }
                }
            }
            a href="/study?exam=all" {"考试题库" small {"选题作答 →"}}
            a href="/study?more=free" {"自由记录" small {"记录其他学习 →"}}
        }
    } else {
        let mut unit = if id == "free" {
            json!({"id":"free","title":"","minutes":30,"track":"other"})
        } else {
            selectable()
                .find(|u| u["id"] == id && !id.ends_with("-read"))
                .ok_or_else(missing)?
                .clone()
        };
        unit["standalone"] = true.into();
        unit["review"] = studied.contains(field(&unit, "title")).into();
        if unit["ai"] == true {
            unit["track"] = "ai".into();
        }
        html! {
            h1 {(if id=="free" {"自由记录"} else {field(&unit,"title")})}
            p {"保存后计入今天的学习时长，后续安排会自动更新。"}
            (forms::record(0,&unit,date,None))
        }
    };
    Ok(reader(owner, date, records, body))
}

pub(super) fn page(
    owner: i32,
    day: &Value,
    records: &Value,
    base: &str,
    is_exam: bool,
    number: &str,
) -> Result<Markup> {
    let date = field(day, "date");
    let body = if base == "all" || (is_exam && base == "agent") {
        directory(is_exam, base == "agent")
    } else {
        let id = format!("{base}-recall");
        let chapter = chapters().find(|t| t["id"] == id).ok_or_else(missing)?;
        if is_exam {
            let index = number
                .parse::<usize>()
                .ok()
                .and_then(|n| n.checked_sub(1))
                .ok_or_else(missing)?;
            let task = exam(&id, index)?;
            html! {
                h1 {(title(chapter))}
                p {"第 "(index+1)" 题 / 共 "(quiz::questions(&id).len())" 题 · 交卷后计入今日用时和复习计划。同章当天多题按最低掌握程度安排。"}
                (forms::record(0,&task,date,None))
            }
        } else {
            let mut read = rows(&COURSE["catalog"])
                .iter()
                .find(|t| t["id"] == format!("{base}-read"))
                .ok_or_else(missing)?
                .clone();
            read["standalone"] = true.into();
            if read["ai"] == true {
                read["track"] = "ai".into();
            }
            let done = rows(records).iter().any(|r| {
                r["title"] == read["title"] && r["outcome"] != "again" && field(r, "date") <= date
            });
            html! {
                h1 {(title(chapter))}
                @if done {
                    p {"已完成学习 · 可随时重读并参加章节考试"}
                    (render(base))
                } @else {
                    (forms::record(0,&read,date,None))
                }
            }
        }
    };
    Ok(reader(owner, date, records, body))
}

fn reader(owner: i32, date: &str, records: &Value, body: Markup) -> Markup {
    let state = json!({"date":date,"owner":owner,"tasks":[],"completed":[],"upcoming":[]});
    html! {
        p id="study-status" role="status" class="sr-only"{}
        div data-course-page {
            nav {a href="/study" {"← 今日任务"} a href="/study?lesson=all" {"课程目录"} a href="/study?exam=all" {"考试题库"}}
            (body)
        }
        div id="study-support" hidden data-state=(state.to_string()){(forms::history(records,date))}
    }
}
