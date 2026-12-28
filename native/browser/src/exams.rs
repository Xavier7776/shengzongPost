use super::*;
use maud::{Markup, html};
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
};
mod studio;

#[derive(Serialize, Deserialize, Default)]
struct Round {
    ids: Vec<usize>,
    pos: usize,
    answers: BTreeMap<usize, String>,
    #[serde(default)]
    marks: BTreeSet<usize>,
}
impl Round {
    fn new(ids: Vec<usize>) -> Self {
        Self {
            ids,
            ..Default::default()
        }
    }
    fn valid(&self, n: usize) -> bool {
        self.pos < self.ids.len()
            && self.ids.iter().all(|i| *i < n)
            && self.ids.iter().collect::<BTreeSet<_>>().len() == self.ids.len()
            && self
                .answers
                .iter()
                .all(|(i, a)| self.ids.contains(i) && LETTERS.contains(&a.as_str()))
            && self.marks.iter().all(|i| self.ids.contains(i))
    }
}
const LETTERS: [&str; 4] = ["A", "B", "C", "D"];
struct Exam {
    key: String,
    questions: Vec<Value>,
    round: Round,
    large: bool,
    title: String,
}
thread_local! {static CURRENT:RefCell<Option<Exam>>=const{RefCell::new(None)};}
fn field<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
fn options(q: &Value, choice: &str, small: bool) -> Markup {
    let answered = !choice.is_empty();
    html! {@for (i,k) in LETTERS.into_iter().enumerate(){
    @let text=q["options"][k].as_str().or_else(||q["options"][i].as_str()).unwrap_or_default();
    @let right=answered&&q["answer"]==k;
    @let wrong=choice==k&&!right;
    button type="button" data-exam=(k) disabled[small&&answered] aria-disabled=(answered)
    class=(if small{"ms-choice"}else if right{"right"}else if wrong{"wrong"}else{""})
    data-status=(if right{"correct"}else if wrong{"miss"}else{""}){
    b{(k)}span{(text)}
    @if right||wrong{i aria-label=(if right{"正确答案"}else{"选错了"}){(if right{"✓"}else{"×"})}}
    }
    }}
}
impl Exam {
    fn storage(&self) -> Option<web_sys::Storage> {
        if matches!(self.key.as_str(), "training" | "builder") {
            return None;
        }
        win().session_storage().ok().flatten()
    }
    fn key(&self) -> String {
        format!("exam:v1:{}", self.key)
    }
    fn wrong(&self) -> Vec<usize> {
        let r = &self.round;
        r.ids
            .iter()
            .copied()
            .filter(|idx| {
                r.answers
                    .get(idx)
                    .is_some_and(|c| self.questions[*idx]["answer"] != *c)
            })
            .collect()
    }
    fn act(&mut self, cmd: &str) {
        let wrong = self.wrong();
        let r = &mut self.round;
        let id = r.ids[r.pos];
        let n = r.ids.len();
        let next = |filter: &dyn Fn(usize) -> bool| {
            (1..=n)
                .map(|i| (r.pos + i) % n)
                .find(|&i| filter(r.ids[i]))
                .unwrap_or(r.pos)
        };
        match cmd {
            "large" => self.large = !self.large,
            "mark" => {
                if !r.marks.remove(&id) {
                    r.marks.insert(id);
                }
            }
            "review" => r.pos = next(&|i| r.marks.contains(&i)),
            "prev" => r.pos = r.pos.saturating_sub(1),
            "next" => r.pos = (r.pos + 1).min(n - 1),
            "unanswered" => r.pos = next(&|i| !r.answers.contains_key(&i)),
            "wrong" if !wrong.is_empty() => *r = Round::new(wrong),
            "restart" => *r = Round::new((0..self.questions.len()).collect()),
            k if LETTERS.contains(&k) => {
                if r.answers.contains_key(&id) {
                    return;
                }
                r.answers.insert(id, k.into());
            }
            s => {
                if let Ok(i) = s.parse::<usize>()
                    && i < n
                {
                    r.pos = i
                } else {
                    return;
                }
            }
        }
        if let Some(storage) = self.storage() {
            let _ = storage.set_item(&self.key(), &serde_json::to_string(&self.round).unwrap());
        }
        self.render();
        let selector = match cmd {
            "large" => "[data-exam=large]",
            "mark" => "[data-exam=mark]",
            k if LETTERS.contains(&k) => "#exam [role=status]",
            _ => "#exam h2[tabindex],#exam .ms-result",
        };
        if let Some(e) = find(selector).and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok()) {
            let _ = e.focus();
        }
    }
    fn view(&self) -> Markup {
        let r = &self.round;
        let pos = r.pos;
        let n = r.ids.len();
        let id = r.ids[pos];
        let q = &self.questions[id];
        let choice = r.answers.get(&id).map(String::as_str).unwrap_or_default();
        let answered = !choice.is_empty();
        let answer = field(q, "answer");
        let marked = r.marks.contains(&id);
        let done = r.answers.len();
        let wrong = self.wrong().len();
        let score = done - wrong;
        let pct = |a: usize| format!("{}%", (100 * a + n / 2) / n);
        let training = self.key == "training";
        if training || self.key == "builder" {
            return html! {
            section.ms-result tabindex="-1" aria-label=(if training{"书店自提情景练习"}else{"试做练习"}){
            div.ms-preview{div{h2{(if training{if n==self.questions.len(){"到店自提"}else{"错题重练"}}else{&self.title})}
            @if !training{p{"已生成 "(n)" 题 · 答对 "(score)" 题"}}}strong{(pos+1)" / "(n)}}
            progress aria-label="本轮已答" max=(n) value=(done){}
            @if training{blockquote.rule{b{"店内规定 · 第 "(field(q,"ref"))" 条"}(field(q,"quote"))}}
            h3{(field(q,"stem"))}(options(q,choice,true))
            div role="status" tabindex="-1"{@if answered{article data-good=(answer==choice){strong{@if answer==choice{"答对了"}@else{"你选了 "(choice)}" · 正确答案 "(answer)}p{(field(q,"why"))}
            @if training&&done==n{p{"本轮答对 "(score)" / "(n)" 题。"}}}}}
            @if !training||answered{div.ms-row.ms-turn{
            @if !training{button.ms-lite data-exam="prev" disabled[pos==0]{"上一题"}}
            @if pos+1<n{button.ms-main data-exam="next"{(if training{"下一题"}else{"下一题 →"})}}
            @else if done<n{button.ms-main data-exam="unanswered"{"继续未答题"}}
            @else if training{button.ms-lite data-exam="restart"{"重新做全部"}@if wrong>0{button.ms-main data-exam="wrong"{"重练 "(wrong)" 道错题"}}@else{a.ms-main href="#samples"{"查看免费模板"}}}
            @else{button.ms-main data-exam="restart"{"重新练习"}}
            }}
            }};
        }
        html! {
        section.quiz aria-label="答题区" data-large=(self.large){
        div.bar{div.index{span{(format!("{:02}",pos+1))}" / "(n)b{"单选题"}}
        div.toggles{button data-exam="large" aria-label="大字号" aria-pressed=(self.large){"Tᴛ"}
        button data-exam="mark" aria-pressed=(marked){(if marked{"⚑ 已标记"}else{"⚐ 标记"})}}}
        div.topic{(field(q,"domain"))}h2 tabindex="-1"{(field(q,"stem"))}
        div.answers role="group" aria-label="选择答案，选中后立即判题"{(options(q,choice,false))}
        @if answered{
        div.feedback data-good=(choice==answer) tabindex="-1" role="status"{
        strong{@if choice==answer{"答对了！"}@else{"你选了 "(choice)"，正确答案是 "(answer)}}
        p{b{"解析　"}(field(q,"why"))}}
        div.actions{
        @if done==n{strong{"本轮答对 "(score)" / "(n)" 题"}
        @if wrong>0{button.primary data-exam="wrong"{"重练 "(wrong)" 道错题 →"}}
        button.back data-exam="restart"{"↺ 重做整组"}
        }@else{button.primary data-exam="unanswered"{"下一道未答题 →"}}
        }
        }@else{p.hint{"选中即判题，可查看解析。"}}
        div.turn{button data-exam="prev" disabled[pos==0]{"← 上一题"}a href="#sheet"{"答题卡"}button data-exam="next" disabled[pos+1==n]{"下一题 →"}}
        }
        section.map id="sheet" aria-label="答题卡" tabindex="-1"{
        div.summary{div.ring role="progressbar" aria-label="本轮进度" aria-valuenow=(done) aria-valuemin="0" aria-valuemax=(n) style=(format!("background:conic-gradient(#087a64 {}, #d66042 0 {}, #e5edea 0)",pct(score),pct(done))){b{(pct(done))}}
        div{h2{"答题卡"}p{"已答 "(done)" / "(n)}}}
        div.tally{span{"答对 " b{(score)}}span{"答错 " b{(wrong)}}span{"未答 " b{(n-done)}}}
        div.numbers{@for (j,idx) in r.ids.iter().enumerate(){
        @let state=match r.answers.get(idx){None=>("","未答",""),Some(a) if self.questions[*idx]["answer"]==*a=>("right","答对","✓"),_=>("wrong","答错","×")};
        @let mark=r.marks.contains(idx);
        button data-exam=(j) aria-current=[(j==pos).then_some("step")] aria-label=(format!("第{}题，{}{}",j+1,state.1,if mark{"，已标记"}else{""})) class=(state.0){
        @if mark{i aria-hidden="true"{}}(j+1) (state.2)
        }
        }}
        @if !r.marks.is_empty(){button.review data-exam="review"{"查看标记题 · "(r.marks.len())" →"}}
        }
        }
    }
    fn render(&self) {
        if let Some(host) = find("#exam") {
            host.set_inner_html(&self.view().into_string())
        }
    }
}
fn start(key: &str, questions: Vec<Value>, title: String) {
    if questions.is_empty() {
        return;
    }
    let mut exam = Exam {
        key: key.into(),
        round: Round::new((0..questions.len()).collect()),
        questions,
        large: false,
        title,
    };
    if let Some(storage) = exam.storage()
        && let Ok(Some(raw)) = storage.get_item(&exam.key())
        && let Ok(r) = serde_json::from_str::<Round>(&raw)
        && r.valid(exam.questions.len())
    {
        exam.round = r
    }
    exam.render();
    CURRENT.replace(Some(exam));
}
pub fn init() -> Result<(), JsValue> {
    let Some(host) = find("#exam") else {
        return Ok(());
    };
    if let Some(data) = host.get_attribute("data-questions") {
        start(
            &host.get_attribute("data-key").unwrap_or_default(),
            serde_json::from_str(&data).unwrap_or_default(),
            String::new(),
        )
    }
    listen(&host, "click", |e| {
        if let Some(cmd) = target(&e)
            .and_then(|t| t.closest("[data-exam]").ok().flatten())
            .and_then(|b| b.get_attribute("data-exam"))
        {
            CURRENT.with_borrow_mut(|current| {
                if let Some(exam) = current {
                    exam.act(&cmd)
                }
            })
        }
    })?;
    studio::init()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn session_storage_restores_only_valid_rounds() {
        let r: Round =
            serde_json::from_str(r#"{"ids":[1,0],"answers":{"1":"B"},"pos":0,"marks":[1]}"#)
                .unwrap();
        assert!(r.valid(2));
        assert!(!r.valid(1));
        let mut dup = Round::new(vec![0, 0]);
        assert!(!dup.valid(2));
        dup.ids = vec![0, 1];
        dup.answers.insert(1, "E".into());
        assert!(!dup.valid(2));
    }
    #[test]
    fn every_subject_has_renderable_content() {
        let items: Vec<Value> =
            serde_json::from_str(include_str!("../../../app/exams/catalog.json")).unwrap();
        for item in items {
            let questions = item["q"].as_array().unwrap().clone();
            let mut exam = Exam {
                key: field(&item, "id").into(),
                round: Round::new((0..questions.len()).collect()),
                questions,
                large: false,
                title: String::new(),
            };
            for idx in 0..exam.questions.len() {
                exam.round.pos = idx;
                let q = &exam.questions[idx];
                let answer = field(q, "answer");
                assert!(LETTERS.contains(&answer));
                assert!(LETTERS.iter().all(|k| !field(&q["options"], k).is_empty()));
                exam.round.answers.insert(idx, answer.to_owned());
                assert!(exam.view().into_string().contains("答对了！"));
            }
            assert!(exam.wrong().is_empty());
            assert!(exam.view().into_string().contains("重做整组"));
        }
    }
}
