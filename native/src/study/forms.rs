use super::*;

const FOCUS: &str = "focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-blue-600";
pub(super) const LABEL: &str = "grid min-w-0 gap-1.5 text-sm font-medium text-slate-700";
pub(super) fn control() -> String {
    format!(
        "min-h-12 w-full min-w-0 rounded-lg border border-slate-500 bg-white px-3 py-2 text-base text-slate-900 placeholder:text-slate-500 hover:border-slate-600 {FOCUS}"
    )
}
pub fn button(primary: bool) -> String {
    let color = if primary {
        "bg-blue-600 text-white enabled:hover:bg-blue-700"
    } else {
        "border border-slate-300 bg-white text-slate-700 enabled:hover:border-blue-400 enabled:hover:text-blue-700"
    };
    format!(
        "inline-flex min-h-12 items-center justify-center gap-2 rounded-lg px-3.5 py-2 text-sm font-semibold transition-colors disabled:cursor-not-allowed disabled:opacity-50 {FOCUS} {color}"
    )
}
pub(super) fn options(items: &[(&str, &str)], current: &str) -> Markup {
    html! {@for (key,title) in items{option value=(key) selected[*key==current]{(title)}}}
}
fn cancel() -> Markup {
    html! {button type="button" class=(button(false)) data-action="cancel"{"取消"}}
}
pub fn record(i: usize, t: &Value, date: &str, forecast: Option<&str>) -> Markup {
    let unit = field(t, "id");
    let project = guides::has(unit);
    let lesson = unit
        .strip_suffix("-read")
        .filter(|base| quiz::LESSONS[format!("{base}-recall")].is_object());
    let standalone = t["standalone"] == true;
    let question = t["question"].as_str();
    let early = forecast.is_some();
    let id = if let Some(planned) = forecast {
        format!("early-{i}-{planned}")
    } else {
        format!("record-{i}")
    };
    let heading = if question.is_some() {
        "闭卷自测"
    } else if lesson.is_some() {
        "学习新知识"
    } else if project {
        field(t, "title")
    } else if early {
        "提前完成任务"
    } else {
        "新增记录"
    };
    let track = field(t, "track");
    html! {div id=(id) class="col-span-full [&>form]:mt-1" data-editor{
        form method="post" data-record=(i) data-early[early] class="mt-7 rounded-xl border border-slate-200 bg-white p-4 sm:p-6" aria-label=(heading){
            h2 tabindex="-1" class="mb-5 text-xl font-bold tracking-tight"{(heading)}
            @if let Some(planned) = forecast {
                input type="hidden" name="planned" value=(planned);
                p data-early-info{"原计划 "(planned)"。完成后计入今天，后续任务和复习会重新安排。"}
            }
            @if (early || standalone) && lesson.is_none() {
                @if let Some(url)=t["href"].as_str().or_else(||t["url"].as_str()).filter(|url|url.starts_with("https://")){
                    a href=(url) target="_blank" rel="noreferrer" {
                        (if track=="algorithm" {"打开题目"} else {"查看学习资料"})(icon("arrow-up-right","size-4"))
                    }
                }
            }
            @if project { (guides::render(unit)) }
            @if question.is_some() || lesson.is_some() {
                fieldset class="min-w-0 space-y-4" {
                    input type="hidden" name="title" value=(field(t,"title"));
                    input type="hidden" name="date" value=(date);
                    input type="hidden" name="track" value=(track);
                    input type="hidden" name="outcome" value="independent";
                    @if let Some(prompt) = question {
                        @if standalone {input type="hidden" name="exam" value="1";}
                        input type="hidden" name="unit" value=(unit);
                        input type="hidden" name="variant" value=(t["variant"]);
                        div data-quiz { p tabindex="-1" data-question {(prompt)} }
                        label class=(LABEL) {"我的回答"
                            textarea class=(control()) name="note" required rows=(if unit=="java-28-recall"{14}else{6}) maxlength="3500" spellcheck="false" placeholder="写下思路或代码，提交后由 AI 批改" {}
                        }
                    } @else if let Some(base) = lesson {
                        (lessons::render(base))
                        @if let Some(url) = t["href"].as_str().or(t["url"].as_str()).filter(|url|url.starts_with("https://")) {
                            a href=(url) target="_blank" rel="noreferrer" {"延伸阅读" (icon("arrow-up-right","size-4"))}
                        }
                        label class=(LABEL) {"学习笔记（选填）" textarea class=(control()) name="note" rows="3" maxlength="4000" {}}
                        p class="text-sm text-slate-600" {"学完后，从下一个学习日起安排自测。"}
                    }
                    div class="flex flex-wrap items-end justify-between gap-3" {
                        label class=(LABEL) {"用时（分钟）" input class=(control()) name="minutes" type="number" required min="1" max="600" value=(t["minutes"]);}
                        div class="flex flex-wrap gap-2" {@if standalone { a href="/study" {"返回今日任务"} } @else {(cancel())} button type="submit" class=(button(true)){
                            (if question.is_some() {"提交回答并批改"} else if early {"提前学完"} else {"完成学习"})
                        }}
                    }
                }
            } @else {
                fieldset class="min-w-0 space-y-4"{
                    label class=(LABEL){"学习内容（必填）" input name="title" readonly[early || project || (standalone && unit!="free")] required maxlength="160" value=(field(t,"title")) class=(control());}
                    div class="grid min-w-0 gap-4 min-[390px]:grid-cols-2 md:grid-cols-4"{
                        label class=(LABEL){"日期" input name="date" type="date" readonly[early || standalone] required min="1000-01-01" max="9999-12-31" class=(control()) value=(date);}
                        label class=(LABEL){"方向" select name="track" class=(control()){(options(&TRACKS,if track=="balanced"{"other"}else{track}))}}
                        label class=(LABEL){"用时（分钟）" input name="minutes" type="number" required min="1" max="600" value=(t["minutes"].as_i64().unwrap_or(30).min(600)) class=(control());}
                        label class=(LABEL){"学习结果" select name="outcome" required class=(control()){option value="" disabled selected{"选择结果"} (options(&OUTCOMES,""))}}
                    }
                    label class=(LABEL){(if project {"实践记录（选填）"} else {"笔记（选填）"}) textarea name="note" rows=(if project {5} else {3}) maxlength="4000" placeholder=[project.then_some("写下测试输入、实际结果和你对追问的回答")] class=(control()){}}
                    div class="flex flex-wrap items-center justify-between gap-3"{
                        label class="inline-flex min-h-12 cursor-pointer items-center gap-2 text-sm font-medium"{
                            input name="review" type="checkbox" class="h-4 w-4 accent-blue-700" checked[t["review"]==true||t["practice"]==true]; "这次是复习"
                        }
                        div class="flex flex-wrap gap-2"{@if standalone {a href="/study?more=all" {"继续选课"}} @else {(cancel())} button type="submit" class=(button(true)){(if early {"确认提前完成"}else{"保存记录"})}}
                    }
                }
            }
        }
    }}
}
pub fn edit(day: &Value) -> Markup {
    html! {div id="edit-day" data-editor class="border-t border-slate-200"{
        form aria-label="调整当日计划" method="post" class="px-4 py-5 sm:px-6"{
            fieldset class="min-w-0"{
                div class="grid gap-3 sm:grid-cols-3"{
                    label class=(LABEL){"学习目标（分钟）" input name="minutes" type="number" min="0" max="1440" placeholder="使用日常目标" class=(control()) value=[day["minutes"].as_i64()];}
                    label class=(LABEL){"学习模式" select name="mode" class=(control()){(options(&[("normal","标准"),("busy","忙碌（目标 30 分钟）"),("rest","休息")],field(day,"mode")))}}
                    label class=(LABEL){"优先方向" select name="focus" class=(control()){
                        option value="balanced"{"按原计划"} (options(&TRACKS[..5],field(day,"focus")))
                    }}
                }
                div class="mt-3 grid gap-3 sm:grid-cols-[minmax(0,1fr)_10rem]"{
                    label class=(LABEL){"自定义任务（选填）" input name="extra-title" maxlength="120" placeholder="例如阅读 STM32 GPIO 手册" value=(field(&day["extra"],"title")) class=(control());}
                    label class=(LABEL){"任务时长（分钟）" input name="extra-minutes" type="number" min="1" max="1440" value=(day["extra"]["minutes"].as_i64().unwrap_or(20)) class=(control());}
                }
                div class="mt-4 flex flex-wrap items-center gap-2"{
                    button type="submit" class=(button(true)){"保存这一天"} (cancel()) button type="button" class=(button(false)) data-action="reset-day"{"恢复日常安排"}
                }
            }
        }
    }}
}
pub fn history(records: &Value, date: &str) -> Markup {
    html! {dialog class="dialog" id="study-history" aria-label="历史记录"{
                    @if std::env::var("OPENCODE_GO_API_KEY").is_ok_and(|v|!v.trim().is_empty()){details class="rounded-xl border border-slate-200 bg-white p-4 mt-4" id="study-ai"{
            summary class="cursor-pointer font-semibold"{"AI 计划助手"}
            label class="block mt-3"{"选择日期 " input type="date" id="proposal-date" value=(date);}
            textarea id="proposal-question" placeholder="提问或调整接下来一周的安排" rows="2" maxlength="800" class="mt-3 w-full rounded-lg border p-3"{}
            button data-action="proposal" class=(button(false)){"生成建议"}
            p id="proposal-info" class="text-sm whitespace-pre-wrap mt-3" aria-live="polite"{}
            button data-action="accept-plan" hidden class=(button(false)){"应用调整"}
            }
    }header{h2{"历史记录"}button aria-label="关闭" data-action="close-history"{(icon("x","size-5"))}}
            div class="history"{
                div.switches{@for (tab,label) in [("tasks","任务"),("notes","笔记"),("questions","刷题")]{button data-action=(format!("archive/{tab}")) aria-pressed=(tab=="tasks"){(label)}}}
                input id="history-search" type="search" aria-label="查找历史记录" placeholder="按日期或关键词查找";
                p id="history-info" role="status" hidden{}
                p id="no-history-results" hidden[!rows(records).is_empty()]{"暂无历史记录。"}
                @for group in rows(records).chunk_by(|a,b|a["date"]==b["date"]){
                    section data-log="tasks" data-day=(field(&group[0],"date")){h3{(field(&group[0],"date"))}
                    @for row in group{
                        div class="log"{(icon("circle-check","")) div{
                            b{(field(row,"title"))}
                            small{(row["minutes"].as_i64().unwrap_or(0))" 分钟 · "(if field(row,"note").starts_with("AI 批改 · ") {quiz::mastery(field(row,"outcome"))} else {label(&OUTCOMES,field(row,"outcome"))})}
                            @if !field(row,"note").is_empty(){p{(field(row,"note"))}}
                        }}
                    }}
                }
                button.text id="history-more" data-action="more-history" hidden{"查看更早记录"}
            }
        }}
}
