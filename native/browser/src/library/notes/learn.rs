use super::*;
use maud::html;
use std::cell::RefCell;
thread_local! {static CARD:RefCell<Value>=const{RefCell::new(Value::Null)};static THREAD:RefCell<Value>=const{RefCell::new(Value::Null)};static TURN:Cell<u32>=const{Cell::new(0)};}
pub(super) fn f<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
pub(super) fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
pub(super) fn data(e: &Element, k: &str) -> Value {
    serde_json::from_str(&attr(e, k)).unwrap_or_default()
}
fn url(n: &Value) -> String {
    format!("/notes?id={}", f(n, "id"))
}
fn active() -> Option<String> {
    find("#notes-host")
        .map(|n| id(&n))
        .filter(|s| !s.is_empty())
}
fn auto() -> String {
    format!("study.autoInsights.{}", owner())
}
pub(super) fn init() -> Outcome<()> {
    if let Some(s) = find("[data-action=enable]") {
        let on = win()
            .local_storage()?
            .and_then(|s| s.get_item(&auto()).ok().flatten())
            .as_deref()
            == Some("true");
        set(&s, "aria-checked", on);
        let d = data(&el("#notes-host")?, "data-summary");
        if on && d["generated"].is_null() && d["covered"].as_u64().unwrap_or(0) > 0 {
            run(async {
                let v = collection("insights", json!({"type":"generate"})).await?;
                if v["generated"].is_string() {
                    win().location().reload()?
                }
                Ok(())
            })
        }
    }
    Ok(())
}
pub(super) async fn home(a: &str, host: &Element) -> Outcome<()> {
    if a == "enable" {
        let b = el("[data-action=enable]")?;
        let on = attr(&b, "aria-checked") != "true";
        if let Some(storage) = win().local_storage()? {
            storage.set_item(&auto(), if on { "true" } else { "false" })?
        }
        set(&b, "aria-checked", on);
        if !on {
            return Ok(());
        }
    }
    if matches!(a, "enable" | "refresh" | "retry") {
        notify("正在生成学习总结…");
        collection(
            "insights",
            json!({"type":if a=="refresh"{"refresh"}else{"generate"}}),
        )
        .await?;
        return win().location().reload();
    }
    let Some((kind, i)) = a.split_once('/') else {
        return Ok(());
    };
    let field = match kind {
        "step" | "mark" => "path",
        "weak" => "weak",
        "point" => "points",
        _ => return Ok(()),
    };
    let d = data(host, "data-summary");
    let n = &d[field][i.parse::<usize>().map_err(|_| "无效记录")?];
    if kind == "mark" {
        collection(
            "insights",
            json!({"type":"step","id":n["id"],"revision":n["revision"],"done":n["done"]!=true}),
        )
        .await?;
        win().location().reload()?
    } else if n["id"].is_string() {
        go(&url(n))
    }
    Ok(())
}
async fn read(q: &str) -> Outcome<Value> {
    let r = account::request(
        &format!("/api/admin/notes/learn?type={q}"),
        "GET",
        &Value::Null,
        None,
    )
    .await?;
    let v = account::data(&r).await?;
    if !r.ok() {
        return Err(f(&v, "error").into());
    }
    Ok(v)
}
fn render(markup: maud::Markup) -> Outcome<()> {
    el("#learn-panel")?.set_inner_html(&markup.into_string());
    Ok(())
}
fn ask(thread: &Value) -> Outcome<()> {
    let mode = f(thread, "scope");
    THREAD.with_borrow_mut(|t| *t = thread.clone());
    render(html! {
    div.study-row{button data-learn="threads"{"问答历史"}button data-learn="new"{"新会话"}}
    @for m in list(&thread["messages"]).iter().rev(){
    div.study-card{strong{(f(m,"question"))}p{(f(m,"answer"))}
    @for s in list(&m["sources"]){a href=(url(s)){(f(s,"title"))}blockquote{(f(s,"quote"))}}
    }}
    select id="ask-range" aria-label="提问范围" disabled[!thread.is_null()]{
    @for (key,label) in [("all","全部笔记"),("one","当前笔记"),("linked","当前及关联笔记")]{
    option value=(key) selected[mode==key] disabled[key!="all"&&active().is_none()&&mode!=key]{(label)}
    }}
    textarea id="ask-question" placeholder="向笔记提问" rows="4" maxlength="600"{}
    button.primary data-learn="ask"{"发送"}
    p.hint{"仅依据所选笔记正文回答，点击出处查看原文。"}
    })
}
fn related(v: &Value, host: &Element) -> Outcome<()> {
    let items = data(host, "data-nodes");
    let linked = list(&v["linked"]);
    let id = id(host);
    render(html! {
    a href="/notes?graph"{"知识图谱 ↗"}
    @if id.is_empty(){p.hint{"请先打开一篇笔记。"}}@else{
    h2{"双向关联 · "(linked.len())}
    @for n in linked{div.study-row{a href=(url(n)){(f(n,"title"))}button data-learn="unlink" data-id=(f(n,"id")) title="取消关联"{"取消关联"}}}
    select id="other-note" aria-label="选择关联笔记"{option value=""{"选择笔记"}@for n in list(&items){@if n["id"]!=id&&!linked.iter().any(|l|l["id"]==n["id"]){option value=(f(n,"id")){(f(n,"title"))}}}}
    button.primary data-learn="link"{"添加关联"}
    h2{"相关笔记"}div id="related"{(suggestions(&v["related"]))}
    button data-learn="suggest"{"AI 推荐关联"}
    }})
}
fn suggestions(items: &Value) -> maud::Markup {
    html! {@for n in list(items){div.study-card{a href=(url(n)){(f(n,"title"))}small{(f(n,"reason"))}button data-learn="link" data-id=(f(n,"id")){"添加关联"}}}}
}
fn deck(d: &Value) -> Outcome<()> {
    let s = &d["settings"];
    let q = &d["cards"][0];
    CARD.with_borrow_mut(|v| *v = q.clone());
    render(html! {
    strong{"今日已练 "(d["completed"])" / "(s["goal"])}
    p.hint{"待复习 "(d["due"])" · 共 "(d["total"])" 题"}
    @if q.is_object(){div.study-card{
    a href=(url(q)){(f(q,"title"))}
    p{(f(q,"question"))}button.primary data-learn="reveal"{"查看答案"}
    div id="review-answer" hidden{p{(f(q,"answer"))}div.study-row{@for (k,name) in [("again","忘记"),("hard","模糊"),("good","记住")]{button data-learn="grade" data-kind=(k){(name)}}}}
    }}@else{p.study-card{"今天的复习已完成"}}
    button data-learn="extra"{"继续加练"}
    @if active().is_some(){button data-learn="quiz"{"AI 生成自测题"}button data-learn="single"{"复习当前笔记"}}
    details{summary{"复习计划"}label{"每日目标" input id="review-goal" type="number" min="1" max="100" value=(s["goal"]);}label{"每日新题" input id="review-new" type="number" min="0" value=(s["newLimit"]);}label{"重点目录" input id="review-focus" maxlength="60" value=(f(s,"focus"));} label{input type="checkbox" id="weak-first" checked[s["weakFirst"]==true];"薄弱题优先"}button.primary data-learn="settings"{"保存计划"}}
    })
}
pub(super) async fn tab(name: &str) -> Outcome<()> {
    let host = el("#notes-host")?;
    set(&host, "data-right", true);
    if win().inner_width()?.as_f64().unwrap_or(0.) < 900. {
        set(&host, "data-left", false)
    }
    for b in elements(".tabs [data-tab]") {
        set(&b, "aria-pressed", attr(&b, "data-tab") == name)
    }
    show("#captures", name == "截图");
    show("#learn-panel", name != "截图");
    notify("");
    let token = TURN.get().wrapping_add(1);
    TURN.set(token);
    if name == "截图" {
        return Ok(());
    }
    if DIRTY.get() {
        save().await?
    }
    caption("#learn-panel", "正在加载…");
    match name {
        "关联" => {
            let d = if let Some(id) = active() {
                read(&format!("links&id={id}")).await?
            } else {
                Value::Null
            };
            if token == TURN.get() {
                related(&d, &host)?
            }
        }
        "问答" => {
            let t = THREAD.with_borrow(Clone::clone);
            ask(&t)?
        }
        _ => {
            let d = read("deck").await?;
            if token == TURN.get() {
                deck(&d)?
            }
        }
    }
    Ok(())
}
pub(super) async fn action(b: &Element, host: &Element) -> Outcome<()> {
    if let Some(name) = b.get_attribute("data-tab") {
        return tab(&name).await;
    }
    if b.has_attribute("disabled") {
        return Ok(());
    }
    set(b, "disabled", "");
    notify("");
    let result = operate(b, host).await;
    b.remove_attribute("disabled")?;
    result
}
async fn operate(b: &Element, host: &Element) -> Outcome<()> {
    let op = attr(b, "data-learn");
    let id = active();
    match op.as_str() {
        "new" => ask(&Value::Null)?,
        "threads" => {
            let search = value("#thread-query");
            let q = js_sys::encode_uri_component(&search)
                .as_string()
                .unwrap_or_default();
            let page = attr(b, "data-offset").parse::<usize>().unwrap_or_default();
            let threads = read(&format!("threads&q={q}&offset={page}")).await?;
            render(
                html! {div.study-row{input id="thread-query" value=(search) maxlength="100" placeholder="搜索会话";button data-learn="threads"{"搜索"}}
                @for t in list(&threads).iter().take(20){div.study-row{button data-learn="thread" data-id=(f(t,"id")){(f(t,"title"))}button data-learn="remove" data-id=(f(t,"id")) data-turns=(t["turns"]){"删除"}}}
                @if list(&threads).len()>20{button data-learn="threads" data-offset=(page+20){"下一页"}}
                button data-learn="new"{"新会话"}},
            )?
        }
        "thread" => ask(&read(&format!("thread&id={}", attr(b, "data-id"))).await?)?,
        "remove" => {
            if win().confirm_with_message("删除这段问答历史？")? {
                collection("learn",json!({"type":"removeThread","id":attr(b,"data-id"),"turns":attr(b,"data-turns").parse::<u32>().ok()})).await?;
                ask(&Value::Null)?
            }
        }
        "ask" => {
            if DIRTY.get() {
                save().await?
            }
            let t = THREAD.with_borrow(Clone::clone);
            let range = value("#ask-range");
            let anchor = if t.is_object() {
                t["anchor"].clone()
            } else if range == "all" {
                Value::Null
            } else {
                json!(active())
            };
            let question = value("#ask-question");
            if question.trim().is_empty() {
                return Err("请输入问题。".into());
            }
            let result=collection("learn",json!({"type":"ask","range":range,"question":question,"id":anchor,"thread":t["id"],"turns":t["turns"]})).await?;
            ask(&read(&format!("thread&id={}", f(&result, "id"))).await?)?
        }
        "link" | "unlink" => {
            let other = b
                .get_attribute("data-id")
                .unwrap_or_else(|| value("#other-note"));
            if other.is_empty() {
                return Err("请选择笔记。".into());
            }
            collection(
                "learn",
                json!({"type":"link","id":id,"other":other,"enabled":op=="link"}),
            )
            .await?;
            tab("关联").await?
        }
        "suggest" => {
            let d = collection("learn", json!({"type":"suggest","id":id})).await?;
            el("#related")?.set_inner_html(&suggestions(&d["links"]).into_string())
        }
        "reveal" => {
            show("#review-answer", true);
            visible(b, false)
        }
        "grade" => {
            let q = CARD.with_borrow(Clone::clone);
            collection("learn",json!({"type":"grade","id":q["id"],"key":q["key"],"attempts":q["attempts"],"grade":attr(b,"data-kind")})).await?;
            tab("复习").await?
        }
        "extra" => deck(&read("deck&extra=1").await?)?,
        "single" => deck(&read(&format!("deck&id={}", id.unwrap_or_default())).await?)?,
        "settings" => {
            collection("learn",json!({"type":"settings","id":null,"settings":{"goal":value("#review-goal").parse::<u32>().ok(),"newLimit":value("#review-new").parse::<u32>().ok(),"weakFirst":input("#weak-first").is_some_and(|e|e.checked()),"focus":value("#review-focus")}})).await?;
            tab("复习").await?
        }
        "quiz" => {
            save().await?;
            let v = collection(
                "learn",
                json!({"type":"quiz","id":id,"existing":attr(host,"data-quiz")}),
            )
            .await?;
            if v["revision"] != revision(host) || DIRTY.get() {
                return Err("笔记已更新，请重试。".into());
            }
            let mut quiz = list(&data(host, "data-quiz")).to_vec();
            for item in list(&v["quiz"]) {
                if !quiz.contains(item) && quiz.len() < 100 {
                    quiz.push(item.clone())
                }
            }
            if quiz.len() == list(&data(host, "data-quiz")).len() {
                return Err("没有可添加的新题。".into());
            }
            if win().confirm_with_message("将新生成的自测题添加到当前笔记？")? {
                set(host, "data-quiz", json!(quiz));
                changed();
                save().await?;
                tab("复习").await?
            }
        }
        "analyze" | "format" | "use" => return super::compose::action(&op, host).await,
        _ => {}
    }
    Ok(())
}
