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
}
#[derive(Deserialize)]
struct Task {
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
        if self.date < self.today {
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
                        paragraph("mb-2 text-sm font-medium text-slate-500", &self.label),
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
        let deferred = t.deferred == Some(true);
        let practice = t.practice == Some(true);
        let label = if t.id == "custom" || t.id.starts_with("custom:") {
            if deferred {
                "顺延 · 自定义任务".into()
            } else {
                "自定义任务".into()
            }
        } else {
            let kind = if deferred && practice {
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
        let mut buttons = vec![
            element(
                "span",
                json!({"className":"whitespace-nowrap text-xs font-medium tabular-nums text-slate-600 sm:text-sm"}),
                vec![text(&format!("{} 分钟", t.minutes))],
            ),
            element(
                "button",
                json!({"className":"px-2 py-1.5 text-sm font-medium text-sky-700 hover:underline","action":format!("practice/{i}")}),
                vec![text("练习")],
            ),
        ];
        if self.date <= self.today {
            buttons.push(element("button",json!({"type":"button","aria-label":format!("记录 {}",t.title),"aria-expanded":active,
                "action":format!("record/{i}"),"disabled":self.busy||!self.can_record,
                "className":"inline-flex min-h-9 items-center justify-center gap-1 rounded-lg border border-sky-200 px-3 text-sm font-medium text-sky-700 enabled:hover:bg-sky-50 focus-visible:outline focus-visible:outline-2 focus-visible:outline-blue-600 disabled:opacity-50"
            }),vec![slot("edit"),text("记录")]));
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
            json!({"key":t.id,"className":"grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-3 gap-y-2 py-3.5 sm:gap-4"}),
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
            } else if self.spent >= self.budget {
                "当天的学习时间已用完。"
            } else if pending > 0 {
                "剩余时间不足 15 分钟，复习会顺延。"
            } else {
                "目前没有适合这段时间的任务。可以增加预算或添加自定义任务。"
            };
            items.push(paragraph(
                "border-t border-slate-200 px-4 py-5 text-sm leading-6 text-slate-600 sm:px-6",
                message,
            ));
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
            let rows=self.completed.iter().rev().map(|r|element("li",json!({"key":r.id,"className":"flex items-start gap-2 text-sm leading-5 text-slate-700"}),vec![
                slot("check"),
                element("span",json!({"className":"min-w-0 flex-1 [overflow-wrap:anywhere]"}),vec![text(&r.title)]),
                element("span",json!({"className":"shrink-0 text-xs text-slate-600"}),vec![text(&r.result)])
            ])).collect();
            items.push(block(
                "border-t border-slate-200 bg-slate-50 px-4 py-4 sm:px-6",
                vec![
                    element(
                        "h3",
                        json!({"className":"text-xs font-semibold text-slate-700"}),
                        vec![text(&format!("已记录 {} 项", self.completed.len()))],
                    ),
                    element("ul", json!({"className":"mt-2 space-y-2"}), rows),
                ],
            ));
        }
        items
    }
}

pub fn render(input: &Value) -> Reply {
    let day = Day::deserialize(input).map_err(|_| "无效的日程")?;
    tree(vec![element(
        "section",
        json!({"aria-labelledby":"day-plan-heading","className":"min-w-0 overflow-hidden rounded-xl border border-slate-200 bg-white"}),
        day.content(),
    )])
}
