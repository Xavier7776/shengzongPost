use super::{Node, block, element, slot, text, tree};
use crate::Reply;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Day {
    date: String,
    today: String,
    label: String,
    started: bool,
    paused: bool,
    sunday_rest: bool,
    budget: i32,
    spent: i32,
    due_count: usize,
    busy: bool,
    can_record: bool,
    editing: bool,
    active: Option<String>,
    tasks: Vec<Task>,
    completed: Vec<Completed>,
    extra: Option<Extra>,
    button: String,
    stage: Option<String>,
    just_saved: Option<String>,
    #[serde(default)]
    upcoming: Vec<Preview>,
}
#[derive(Deserialize)]
struct Task {
    track: Option<String>,
    id: String,
    title: String,
    minutes: i32,
    review: bool,
    practice: Option<bool>,
    deferred: Option<bool>,
    subject: String,
    href: Option<String>,
}
#[derive(Deserialize)]
struct Completed {
    id: String,
    title: String,
    result: String,
    minutes: Option<i32>,
    track: Option<String>,
    assessed: Option<bool>,
}
#[derive(Deserialize)]
struct Preview {
    date: String,
    label: String,
    weekday: String,
    started: bool,
    paused: bool,
    rest: bool,
    tasks: Vec<PreviewTask>,
    #[serde(default)]
    done: Vec<String>,
    active: Option<usize>,
}
#[derive(Deserialize)]
struct PreviewTask {
    variant: Option<usize>,
    question: Option<String>,
    id: Option<String>,
    title: String,
    track: String,
    minutes: i32,
    review: bool,
    deferred: Option<bool>,
}
#[derive(Deserialize)]
struct Extra {
    title: String,
    minutes: i32,
}

fn paragraph(class: &str, s: &str) -> Node {
    element("p", json!({"className":class}), vec![text(s)])
}
impl Day {
    fn description(&self) -> String {
        let spent = self.spent;
        let learned = if spent > 0 {
            format!(" · 已学 {spent} 分钟")
        } else {
            String::new()
        };
        if self.finished() {
            format!("已学 {spent} 分钟 · 已记录 {} 项", self.completed.len())
        } else if self.date < self.today {
            format!("已记录 {spent} 分钟")
        } else if self.paused {
            format!("今日已暂停{learned}")
        } else if self.sunday_rest {
            "周日固定休息".into()
        } else if !self.started {
            "六个月学习路线尚未开始".into()
        } else if self.budget == 0 {
            "休息日".into()
        } else {
            let sum: i32 = self.tasks.iter().map(|task| task.minutes).sum();
            format!("待学 {sum} 分钟 · 预算 {} 分钟{learned}", self.budget)
        }
    }
    fn header(&self) -> Node {
        let heading = if self.date == self.today {
            "今日任务"
        } else {
            &self.label
        };
        let mut actions = vec![];
        let css = format!("{} !min-h-9 !px-2.5 !py-1.5 !font-medium", self.button);
        if self.date == self.today && (self.paused || self.started && self.budget > 0) {
            let (icon, title) = if self.paused {
                ("play", "恢复今日计划")
            } else {
                ("pause", "今日暂停")
            };
            actions.push(element(
                "button",
                json!({"type":"button","className":css,"action":"pause",
                "disabled":self.busy||!self.paused&&!self.can_record}),
                vec![slot(icon), text(title)],
            ));
        }
        if self.date < self.today || (!self.sunday_rest && !self.paused) {
            actions.push(element(
                "button",
                json!({"type":"button","className":css,"action":"edit","disabled":self.busy,
                "aria-expanded":self.editing}),
                vec![slot("edit"), text(" 调整当天")],
            ));
        }
        element(
            "header",
            json!({"className":"flex flex-wrap items-start justify-between gap-3 px-4 pb-4 pt-5 sm:px-5 sm:pt-5"}),
            vec![
                element(
                    "div",
                    json!({"aria-live":"polite","aria-atomic":"true","className":"min-w-0 flex-1 basis-48"}),
                    vec![
                        slot("sunrise"),
                        element(
                            "h2",
                            json!({"id":"day-plan-heading","tabIndex":-1,"className":"scroll-mt-24 text-2xl font-bold tracking-tight outline-none"}),
                            vec![text(heading)],
                        ),
                        paragraph(
                            "mt-1.5 text-[13px] leading-5 text-slate-600",
                            &self.description(),
                        ),
                    ],
                ),
                block("flex flex-wrap items-center gap-2", actions),
            ],
        )
    }
    fn task(&self, i: usize, t: &Task) -> Node {
        let quiz = t.id.ends_with("-recall");
        let lesson = t.id.starts_with("java-") && t.id.ends_with("-read");
        let project = t.id.starts_with("project-");
        let action = if project {
            "开始实践"
        } else if quiz {
            "开始自测"
        } else if lesson {
            "开始学习"
        } else {
            "记录"
        };
        let deferred = t.deferred == Some(true);
        let practice = t.practice == Some(true);
        let label = if t.id == "custom" || t.id.starts_with("custom:") {
            if deferred {
                "顺延 · 自定义任务".into()
            } else {
                "自定义任务".into()
            }
        } else {
            let kind = if quiz {
                "测试巩固"
            } else if lesson {
                "首次学习"
            } else if deferred && practice {
                "顺延练习"
            } else if deferred {
                "顺延"
            } else if t.review {
                "到期复习"
            } else if practice {
                "巩固练习"
            } else {
                "新学"
            };
            format!("{kind} · {}", t.subject)
        };
        let color = if t.review {
            "text-blue-800"
        } else {
            "text-slate-600"
        };
        let title = if let Some(href) = &t.href {
            element(
                "a",
                json!({"href":href,"target":"_blank","rel":"noreferrer",
                "className":"inline-block rounded py-1 text-[15px] font-semibold leading-6 text-slate-900 underline-offset-4 [overflow-wrap:anywhere] hover:text-blue-700 hover:underline focus-visible:outline focus-visible:outline-2 focus-visible:outline-blue-600"}),
                vec![text(&t.title), text(" "), slot("external")],
            )
        } else {
            paragraph(
                "py-1 text-[15px] font-semibold leading-6 text-slate-900 [overflow-wrap:anywhere]",
                &t.title,
            )
        };
        let active = self.active.as_ref() == Some(&t.id);
        let mut buttons = vec![element(
            "span",
            json!({"className":"whitespace-nowrap text-xs font-medium tabular-nums text-slate-600 sm:text-sm"}),
            vec![text(&format!("{} 分钟", t.minutes))],
        )];
        if !quiz && !lesson && !project {
            buttons.push(element(
                "button",
                json!({"className":"px-2 py-1.5 text-sm font-medium text-sky-700 hover:underline","action":format!("practice/{i}")}),
                vec![text("练习")],
            ));
        }
        if self.date <= self.today {
            buttons.push(element("button",json!({"type":"button","aria-label":format!("{} {}",action,t.title),"aria-expanded":active,
                "action":format!("record/{i}"),"disabled":self.busy||!self.can_record,
                "className":"inline-flex min-h-9 items-center justify-center gap-1 rounded-lg border border-sky-200 px-3 text-sm font-medium text-sky-700 enabled:hover:bg-sky-50 focus-visible:outline focus-visible:outline-2 focus-visible:outline-blue-600 disabled:opacity-50"
            }),vec![slot("edit"),text(action)]));
        }
        let mut row = vec![
            block(
                "min-w-0",
                vec![
                    element(
                        "p",
                        json!({"className":format!("flex items-center gap-1.5 text-xs font-medium leading-5 {color}")}),
                        vec![slot(&format!("track{i}")), text(&label)],
                    ),
                    title,
                ],
            ),
            block(
                "flex shrink-0 flex-col items-end gap-0.5 sm:flex-row sm:items-center sm:gap-4",
                buttons,
            ),
        ];
        if active {
            row.push(block("col-span-full [&>form]:mt-1", vec![slot("editor")]))
        }
        element(
            "li",
            json!({"key":t.id,"data-track":t.track,"className":"grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-3 gap-y-2 py-3.5 sm:gap-4"}),
            row,
        )
    }
    fn content(&self) -> Vec<Node> {
        let mut items = vec![self.header()];
        let past = self.date < self.today;
        let pending = self
            .due_count
            .saturating_sub(self.tasks.iter().filter(|t| t.review).count());
        if self.editing {
            items.push(block("border-t border-slate-200", vec![slot("editor")]))
        }
        if !past && !self.tasks.is_empty() {
            items.push(element("ol",json!({"className":"divide-y divide-slate-200 border-t border-slate-200 px-4 sm:px-6"}),
                self.tasks.iter().enumerate().map(|(i,t)|self.task(i,t)).collect()));
            if pending > 0 {
                items.push(paragraph(
                    "border-t border-slate-200 px-4 py-3 text-sm text-slate-600 sm:px-6",
                    &format!("还有 {pending} 项到期复习将顺延。"),
                ))
            }
        } else if !past || self.completed.is_empty() {
            let message = if past {
                "这一天没有学习记录。"
            } else if self.paused {
                "未完成的任务已按后续学习日的可用时间重新安排。"
            } else if !self.started {
                "今日暂无安排。"
            } else if self.budget == 0 {
                "未完成的复习会留到下一个学习日。"
            } else if self.finished() {
                "今日任务全部完成"
            } else if self.spent >= self.budget {
                "当天的学习时间已用完。"
            } else if pending > 0 {
                "剩余时间不足 15 分钟，复习会顺延。"
            } else {
                "目前没有适合这段时间的任务。可以增加预算或添加自定义任务。"
            };
            if self.finished() {
                items.push(element(
                    "div",
                    json!({"role":"status","data-complete":true}),
                    vec![slot("finished"), text(message)],
                ));
            } else {
                items.push(paragraph(
                    "border-t border-slate-200 px-4 py-5 text-sm leading-6 text-slate-600 sm:px-6",
                    message,
                ));
            }
        }
        if let Some(e) = &self.extra
            && self.started
            && self.budget > 0
            && !past
            && !self.tasks.iter().any(|t| t.id == "custom")
            && !self.completed.iter().any(|r| r.title == e.title)
        {
            items.push(paragraph(
                "border-t border-slate-200 px-4 py-3 text-sm leading-6 text-slate-600 sm:px-6",
                &format!(
                    "自定义任务「{}」需要 {} 分钟。增加当天预算后才能排入。",
                    e.title, e.minutes
                ),
            ));
        }
        if !self.completed.is_empty() {
            let rows = self.completed.iter().enumerate().rev().map(|(i,r)| {
                let active = r.assessed == Some(true) && self.just_saved.as_ref()==Some(&r.id);
                let mut heading = vec![slot("check"), element("span",json!({}),vec![text(&r.title)]),
                    element("small",json!({}),vec![text(&r.result)])];
                if let Some(minutes) = r.minutes {
                    heading.push(element("small",json!({}),vec![text(&format!("{minutes} 分钟"))]));
                }
                element("li",json!({"key":r.id,"data-track":r.track}),vec![
                    element("details",json!({"open":active}),vec![
                        element("summary", json!({"data-task-row":true,"id":active.then_some("answer-feedback")}),heading),
                        slot(&format!("completed-{i}"))
                    ])
                ])
            }).collect();
            items.push(element(
                "div",
                json!({"data-completed":true}),
                vec![
                    element(
                        "h3",
                        json!({}),
                        vec![text(&format!("已完成 {} 项", self.completed.len()))],
                    ),
                    element("ul", json!({}), rows),
                ],
            ));
        }
        items
    }
}

pub fn render(input: &Value) -> Reply {
    let day = Day::deserialize(input).map_err(|_| "无效的日程")?;
    let mut nodes = vec![
        day.banner(),
        element(
            "section",
            json!({"aria-labelledby":"day-plan-heading","className":"min-w-0 overflow-hidden rounded-xl border border-slate-200 bg-white"}),
            day.content(),
        ),
    ];
    if !day.upcoming.is_empty() {
        nodes.push(day.forecast())
    }
    if day.celebrate() {
        nodes.push(day.confetti())
    }
    tree(nodes)
}

impl Day {
    fn finished(&self) -> bool {
        self.date == self.today
            && self.started
            && self.can_record
            && !self.paused
            && !self.sunday_rest
            && self.budget > 0
            && self.spent > 0
            && !self.completed.is_empty()
            && self.tasks.is_empty()
            && self
                .extra
                .as_ref()
                .is_none_or(|e| self.completed.iter().any(|r| r.title == e.title))
    }
    fn celebrate(&self) -> bool {
        self.finished()
            && self
                .just_saved
                .as_ref()
                .is_some_and(|id| self.completed.iter().any(|r| &r.id == id))
    }
    fn banner(&self) -> Node {
        let n = self.completed.len();
        let missing_extra = self.extra.as_ref().is_some_and(|e| {
            !self.tasks.iter().any(|t| t.id == "custom")
                && !self.completed.iter().any(|r| r.title == e.title)
        });
        let total = n + self.tasks.len() + usize::from(missing_extra);
        let progress = if total == 0 || self.paused || self.budget == 0 {
            0
        } else {
            100 * n / total
        };
        let title = if self.finished() {
            "今天的学习完成啦！"
        } else if self.paused {
            "今日已暂停"
        } else if !self.started {
            "学习路线尚未开始"
        } else if self.budget == 0 {
            "今天休息"
        } else {
            self.stage.as_deref().unwrap_or("今日学习")
        };
        let summary = if !self.can_record {
            "正在同步学习记录".to_owned()
        } else if self.paused || self.budget == 0 || total == 0 || !self.started {
            format!("已记录 {n} 项")
        } else {
            format!("已完成 {n} / {total} 项")
        };
        element(
            "header",
            json!({"key":"summary","data-study-banner":true}),
            vec![
                element(
                    "time",
                    json!({"dateTime":self.date}),
                    vec![slot("calendar"), text(&self.label)],
                ),
                element(
                    "h1",
                    json!({}),
                    if self.finished() {
                        vec![slot("trophy"), text(title)]
                    } else {
                        vec![text(title)]
                    },
                ),
                element(
                    "p",
                    json!({}),
                    vec![
                        text(&summary),
                        element(
                            "span",
                            json!({}),
                            vec![text(&format!("已学 {} 分钟", self.spent))],
                        ),
                    ],
                ),
                element(
                    "div",
                    json!({"role":"progressbar","aria-label":"今日任务进度","aria-valuenow":progress,"aria-valuemin":0,"aria-valuemax":100}),
                    vec![element(
                        "i",
                        json!({"style":{"width":format!("{progress}%")}}),
                        vec![],
                    )],
                ),
            ],
        )
    }
    fn forecast(&self) -> Node {
        let mut items = vec![element(
            "h2",
            json!({"id":"upcoming-title","tabIndex":-1}),
            vec![slot("upcoming"), text("未来三天")],
        )];
        let early = self.today == self.date && self.can_record;
        if early && self.upcoming.iter().any(|d| !d.tasks.is_empty()) {
            items.push(element(
                "p",
                json!({"data-early-hint":true}),
                vec![text("提前完成计入今天，后续计划自动调整。自测可预览题目。")],
            ));
        }
        for (i, d) in self.upcoming.iter().enumerate() {
            let minutes: i32 = d.tasks.iter().map(|t| t.minutes).sum();
            let label = match i {
                0 => "明天",
                1 => "后天",
                _ => &d.weekday,
            };
            let date = if i < 2 {
                format!("{} · {}", d.label, d.weekday)
            } else {
                d.label.clone()
            };
            let mut row = vec![element(
                "header",
                json!({}),
                vec![
                    element("strong", json!({}), vec![text(label)]),
                    element("time", json!({"dateTime":d.date}), vec![text(&date)]),
                    element(
                        "small",
                        json!({}),
                        vec![text(&if d.paused {
                            "已暂停".to_owned()
                        } else if !d.started {
                            "未开始".to_owned()
                        } else if d.rest {
                            "休息日".to_owned()
                        } else if !d.done.is_empty() && minutes == 0 {
                            "已完成".to_owned()
                        } else if minutes > 0 && !d.done.is_empty() {
                            format!("剩余 {minutes} 分钟")
                        } else if minutes > 0 {
                            format!("{minutes} 分钟")
                        } else {
                            "暂无安排".to_owned()
                        })],
                    ),
                ],
            )];
            if !d.tasks.is_empty() {
                row.push(element(
                    "ul",
                    json!({}),
                    d.tasks
                        .iter()
                        .enumerate()
                        .map(|(index, task)| {
                            let prefix = if task.deferred == Some(true) {
                                "顺延 · "
                            } else if task.review {
                                "复习 · "
                            } else {
                                ""
                            };
                            let mut children = vec![
                                element("span", json!({}), vec![text(prefix), text(&task.title)]),
                                element(
                                    "small",
                                    json!({}),
                                    vec![text(&format!("{} 分钟", task.minutes))],
                                ),
                            ];
                            if task.id.as_deref().is_some_and(|id| id.ends_with("-recall")) {
                                children.insert(1,element("small",json!({}),vec![text("预览题目")]));
                                children = vec![element("details",json!({}),vec![
                                    element("summary",json!({"data-task-row":true}),children),
                                    element("div",json!({"data-quiz":true}),vec![
                                        paragraph("",task.question.as_deref().unwrap_or("请在复习日打开自测。")),
                                        if let (Some(base),Some(n))=(task.id.as_deref().and_then(|s|s.strip_suffix("-recall")),task.variant) {
                                            element("a",json!({"href":format!("/study?exam={base}&n={}",n+1),"className":"text-blue-700 underline"}),vec![text("提前作答 · 交卷计入今天")])
                                        } else {
                                            paragraph("mt-2 text-sm", &format!("{} 开放提交与批改，题目可能随学习进度调整。",d.label))
                                        }
                                    ])
                                ])];
                            } else if early {
                                if task.id.as_deref().is_some_and(|id|id.starts_with("project-")) {
                                    children.insert(1,element("small",json!({}),vec![text("查看实践")]));
                                }
                                let active = d.active == Some(index);
                                children = vec![element(
                                    "button",
                                    json!({
                                        "data-task-row":true,"type":"button","action":format!("early/{index}/{}",d.date),
                                        "aria-label":format!("提前完成 {} {prefix}{}",d.label,task.title),
                                        "aria-expanded":active,"disabled":self.busy
                                    }),
                                    children,
                                )];
                                if active {
                                    children.push(slot("editor"));
                                }
                            }
                            element("li", json!({"data-track":task.track}), children)
                        })
                        .collect(),
                ));
            }
            if !d.done.is_empty() {
                row.push(element(
                    "div",
                    json!({"data-early-done":true}),
                    d.done
                        .iter()
                        .map(|title| {
                            element(
                                "p",
                                json!({}),
                                vec![slot("check"), text(&format!("已提前完成 · {title}"))],
                            )
                        })
                        .collect(),
                ));
            }
            items.push(element(
                "article",
                json!({"key":d.date,"id":format!("forecast-{}",d.date),"tabIndex":-1}),
                row,
            ))
        }
        element(
            "section",
            json!({"key":"forecast","aria-labelledby":"upcoming-title","data-upcoming":true}),
            items,
        )
    }
    fn confetti(&self) -> Node {
        // Keep the particle trajectories stable across data refreshes.
        let colors = [
            "#00bfe8", "#ffd14e", "#ff7491", "#4d81ff", "#13cb9b", "#aa7aff",
        ];
        let pieces = (0..88)
            .map(|i| {
                let side = if i % 2 == 0 { 1 } else { -1 };
                element(
                    "i",
                    json!({"key":i.to_string(),"style":{
                        "left":if side>0{"-1%"}else{"101%"},
                        "backgroundColor":colors[(i*5+i/7)%colors.len()],
                        "--flight":format!("{}vw",side*(8+(i*47%78) as i32)),
                        "--lift":format!("-{}vh",34+i*31%47),
                        "--spin":format!("{}deg",side*(250+(i*83%770) as i32)),
                        "animationDelay":format!("{}ms",i*79%410),
                        "animationDuration":format!("{}ms",1700+i*119%980)
                    }}),
                    vec![],
                )
            })
            .collect();
        element(
            "div",
            json!({"key":"celebration","aria-hidden":true,"data-confetti":true}),
            pieces,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn celebration_requires_a_current_confirmed_finish() {
        let state = json!({
            "date":"2026-12-28","today":"2026-12-28","label":"周一","started":true,
            "paused":false,"sundayRest":false,"budget":30,"spent":30,"dueCount":0,
            "busy":false,"canRecord":true,"editing":false,"button":"button",
            "completed":[{"id":"record-1","title":"测试","result":"独立完成"}],
            "tasks":[],"justSaved":"record-1"
        });
        let day = Day::deserialize(&state).unwrap();
        assert!(day.celebrate());
        let tree = render(&state).unwrap();
        assert_eq!(tree[2]["children"].as_array().unwrap().len(), 88);
        for (key, value) in [
            ("justSaved", Value::Null),
            ("justSaved", json!("previous")),
            ("date", json!("2026-12-27")),
            ("paused", json!(true)),
            ("started", json!(false)),
            ("sundayRest", json!(true)),
            ("canRecord", json!(false)),
            ("completed", json!([])),
            ("budget", json!(0)),
            ("extra", json!({"title":"待处理","minutes":30})),
            (
                "tasks",
                json!([{"id":"1","title":"下一课","subject":"算法","minutes":30,"review":false}]),
            ),
        ] {
            let mut changed = state.clone();
            changed[key] = value;
            assert!(!Day::deserialize(&changed).unwrap().celebrate(), "{key}");
        }
    }
}
