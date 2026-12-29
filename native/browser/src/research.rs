use super::*;
use maud::html;
use std::cell::RefCell;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{HtmlTextAreaElement, MessageEvent, WebSocket};
mod sheets;

type Outcome<T = ()> = Result<T, JsValue>;
fn host(k: &str) -> String {
    find("#research-host")
        .and_then(|e| e.get_attribute(k))
        .unwrap_or_default()
}
fn status(s: &str) {
    caption("#research-state", s)
}
fn error(s: &str) {
    caption("#research-error", s);
    show("#research-error", !s.is_empty())
}
fn task(f: impl Future<Output = Outcome> + 'static) {
    spawn_local(async move {
        if let Err(e) = f.await {
            error(
                &e.as_string()
                    .unwrap_or_else(|| "操作失败，请检查网络后重试".into()),
            )
        }
    })
}
async fn request(path: &str, method: &str, data: Value) -> Outcome<Value> {
    let owner = host("data-uid");
    if owner == "0" {
        return Err("请先登录".into());
    }
    let r = account::request(
        &format!("/api/research/{path}"),
        method,
        &data,
        Some(&owner),
    )
    .await?;
    let body = account::data(&r).await?;
    if !r.ok() {
        return Err(body["error"]
            .as_str()
            .unwrap_or("请求失败，请刷新后重试")
            .into());
    }
    Ok(body)
}
fn text(k: &str) -> String {
    find(k).and_then(|e| e.text_content()).unwrap_or_default()
}
fn textarea(k: &str) -> String {
    find(k)
        .unwrap()
        .unchecked_into::<HtmlTextAreaElement>()
        .value()
        .trim()
        .to_owned()
}
fn tab(key: &str) {
    show("#research-tools", key != "config");
    error("");
    for e in elements("[data-tab]") {
        let active = e.get_attribute("data-tab").as_deref() == Some(key);
        if let Some(class) = e.get_attribute(if active { "data-on" } else { "data-off" }) {
            e.set_class_name(&class);
        }
        let _ = e.set_attribute("aria-pressed", if active { "true" } else { "false" });
        if active {
            caption("#section-name", &e.text_content().unwrap_or_default())
        }
    }
    for e in elements("[data-section]") {
        let _ = e.toggle_attribute_with_force(
            "hidden",
            e.get_attribute("data-section").as_deref() != Some(key),
        );
    }
    match key {
        "sheets" => sheets::load(),
        "history" => task(history()),
        _ => {}
    }
}
async fn history() -> Outcome {
    let v = request("reports", "GET", Value::Null).await?;
    let entries = v["reports"].as_array().ok_or("历史研报加载失败")?;
    find("#report-list").unwrap().set_inner_html(&html!{
 @if entries.is_empty(){p{"暂无历史研报"}}
 @for r in entries{
 div.task{button data-task="open" data-id=(r["id"]){(r["topic"].as_str().unwrap_or_default())}small{(r["created_at"].as_str().unwrap_or_default())}button data-task="delete" data-id=(r["id"]){"删除"}}}
 }.into_string());
    Ok(())
}
async fn report(id: String, action: String) -> Outcome {
    let path = format!("reports/{}", id.parse::<u64>().map_err(|_| "无效编号")?);
    if action == "delete" {
        if win().confirm_with_message("确定删除这份研报吗？")? {
            request(&path, "DELETE", Value::Null).await?;
            history().await?
        }
    } else {
        let v = request(&path, "GET", Value::Null).await?;
        if running() {
            return Err("请等待当前研究完成".into());
        }
        caption(
            "#research-content",
            v["report"]["report_content"].as_str().unwrap_or_default(),
        );
        tab("workspace");
        status("历史研报")
    }
    Ok(())
}
struct Run {
    ws: WebSocket,
    _listeners: Vec<Closure<dyn FnMut(Event)>>,
    start: f64,
    writer: bool,
    sent: bool,
    report: Value,
}
impl Drop for Run {
    fn drop(&mut self) {
        self.ws.set_onopen(None);
        self.ws.set_onmessage(None);
        self.ws.set_onclose(None);
        let _ = self.ws.close();
    }
}
thread_local! {
 static RUN:RefCell<Option<Run>>=const{RefCell::new(None)};
 static PAYMENT:RefCell<Option<String>>=const{RefCell::new(None)};
}
fn running() -> bool {
    RUN.with_borrow(Option::is_some)
}
fn finish(s: &str) -> Option<Run> {
    let run = RUN.take();
    if run.is_some() {
        status(s);
        show("#human-review", false);
        let _ = find("#launch").unwrap().remove_attribute("disabled");
    }
    run
}
fn node(key: &str) {
    for el in elements("[data-node]") {
        let active = el.get_attribute("data-node").as_deref() == Some(key);
        let _ = el.set_attribute("data-active", if active { "true" } else { "false" });
    }
}
fn log(line: &str) {
    let mut s = text("#live-log");
    s.push_str(line);
    s.push('\n');
    if s.len() > 128000 {
        s = s
            .chars()
            .rev()
            .take(64000)
            .collect::<String>()
            .chars()
            .rev()
            .collect()
    }
    for k in ["#live-log", "#all-logs"] {
        caption(k, &s);
        if let Some(e) = find(k) {
            e.set_scroll_top(e.scroll_height())
        }
    }
}
fn message(data: Value) {
    if !RUN.with_borrow(|r| r.as_ref().is_some_and(|r| r.sent)) {
        return;
    }
    let key = data["content"].as_str().unwrap_or_default();
    let out = match &data["output"] {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        v => v.to_string(),
    };
    match data["type"].as_str().unwrap_or_default() {
        "logs" => {
            log(&format!("[{key}] {out}"));
            match key {
                "plan" | "planner_start" => {
                    node("planner");
                    caption(
                        "#research-plan",
                        &format!("{}\n{out}", text("#research-plan")),
                    )
                }
                "writer_start" => {
                    node("writer");
                    RUN.with_borrow_mut(|r| r.as_mut().unwrap().writer = true)
                }
                "research_report" => {
                    node("publisher");
                    caption("#research-content", &out)
                }
                k if k.starts_with("research") => node("researcher"),
                _ => {}
            }
        }
        "human_feedback" => {
            node("human");
            status("等待人工审阅");
            show("#human-review", true);
            tab("workspace")
        }
        "report" if RUN.with_borrow(|r| r.as_ref().unwrap().writer) => {
            if let Some(el) = find("#research-content") {
                let _ = el.append_with_str_1(&out);
            }
        }
        "error" => {
            finish("生成失败");
            error(&out)
        }
        "path" => {
            node("publisher");
            let Some(mut run) = finish("研究完成") else {
                return;
            };
            let content = text("#research-content");
            if content.is_empty() {
                return error("未收到研报正文");
            }
            run.report["report_content"] = content.into();
            run.report["elapsed_seconds"] =
                (((js_sys::Date::now() - run.start) / 1000.0) as u64).into();
            task(async move {
                request("reports", "POST", run.report.clone()).await?;
                log("研报已保存");
                Ok(())
            })
        }
        _ => {}
    }
}
async fn pay(ws: WebSocket, payload: String) -> Outcome {
    let uuid = win().crypto()?.random_uuid();
    let id = PAYMENT.with_borrow_mut(|p| p.get_or_insert(uuid).clone());
    let v = request("points", "POST", json!({"requestId":id})).await?;
    balance(&v["remaining"]);
    if !current(&ws) {
        return Ok(());
    }
    ws.send_with_str(&payload)?;
    PAYMENT.take();
    RUN.with_borrow_mut(|r| r.as_mut().unwrap().sent = true);
    node("browser");
    status("研究中");
    Ok(())
}
fn current(ws: &WebSocket) -> bool {
    RUN.with_borrow(|r| r.as_ref().is_some_and(|r| r.ws == *ws))
}
fn start() -> Outcome {
    if running() {
        return Ok(());
    }
    let topic = textarea("#topic");
    if host("data-uid") == "0" {
        return Err("请先登录".into());
    }
    if topic.is_empty() {
        return Err("请输入研究主题".into());
    }
    let endpoint = host("data-url");
    if endpoint.is_empty() {
        return Err("研究服务未配置，未扣除积分".into());
    }
    let language = text("#language");
    let model = input("#research-model").ok_or("未选择模型")?.value();
    let lang = match language.as_str() {
        "中文" => "chinese",
        "日本語" => "japanese",
        "한국어" => "korean",
        _ => "english",
    };
    let guide = input("#guidelines").ok_or("缺少写作准则")?.value();
    let number = |k| input(k).unwrap().value_as_number() as u32;
    let flag = |k| input(k).unwrap().checked();
    let payload = format!(
        "start {}",
        json!({"task":topic,"report_type":"multi_agents","report_source":"web","tone":"Objective","headers":{"model":model,"language":lang,"max_sections":number("#sections"),"max_plan_revisions":number("#revisions"),"follow_guidelines":flag("#follow"),"guidelines":[guide],"verbose":flag("#verbose"),"include_human_feedback":flag("#human"),"publish_formats":{"markdown":true,"pdf":false,"docx":false}}})
    );
    let ws = WebSocket::new(&endpoint)?;
    let socket = ws.clone();
    let open = Closure::<dyn FnMut(Event)>::new(move |_| {
        let socket = socket.clone();
        let payload = payload.clone();
        task(async move {
            if !current(&socket) {
                return Ok(());
            }
            if let Err(e) = pay(socket.clone(), payload).await {
                if current(&socket) {
                    finish("启动失败");
                    return Err(e);
                }
            }
            Ok(())
        })
    });
    let msg = Closure::<dyn FnMut(Event)>::new(|e: Event| {
        if let Some(s) = e.unchecked_into::<MessageEvent>().data().as_string()
            && let Ok(v) = serde_json::from_str(&s)
        {
            message(v)
        }
    });
    let close = Closure::<dyn FnMut(Event)>::new(|_| {
        finish("连接已关闭");
        error("研究服务连接中断")
    });
    ws.set_onopen(Some(open.as_ref().unchecked_ref()));
    ws.set_onmessage(Some(msg.as_ref().unchecked_ref()));
    ws.set_onclose(Some(close.as_ref().unchecked_ref()));
    RUN.set(Some(Run {
        ws,
        _listeners: vec![open, msg, close],
        start: js_sys::Date::now(),
        writer: false,
        sent: false,
        report: json!({"topic":topic,"model":model,"language":language,"status":"finished"}),
    }));
    find("#launch").unwrap().set_attribute("disabled", "")?;
    for k in [
        "#research-plan",
        "#research-content",
        "#live-log",
        "#all-logs",
    ] {
        caption(k, "")
    }
    tab("workspace");
    status("连接中");
    node("");
    Ok(())
}

async fn action(el: Element) -> Outcome {
    let a = el.get_attribute("data-task").unwrap_or_default();
    match a.as_str() {
        "open" | "delete" => report(el.get_attribute("data-id").unwrap_or_default(), a).await?,
        "feedback" => {
            let reply = textarea("#feedback");
            RUN.with_borrow(|r|r.as_ref().ok_or(JsValue::from_str("连接已关闭"))?.ws.send_with_str(&json!({"type":"human_feedback","content":if reply.is_empty(){"no"}else{&reply}}).to_string()))?;
            find("#feedback")
                .unwrap()
                .unchecked_into::<HtmlTextAreaElement>()
                .set_value("");
            show("#human-review", false);
            status("研究中")
        }
        "stop" => {
            finish("已取消");
        }
        "copy" => {
            JsFuture::from(
                win()
                    .navigator()
                    .clipboard()
                    .write_text(&text("#research-content")),
            )
            .await?;
            status("已复制")
        }
        "download" | "backup" => {
            let (file, contents) = if a == "backup" {
                ("研究表格.json", sheets::copy()?)
            } else {
                ("研报.md", text("#research-content"))
            };
            let data = js_sys::Array::of1(&contents.into());
            let blob = web_sys::Blob::new_with_str_sequence(&data)?;
            let u = web_sys::Url::create_object_url_with_blob(&blob)?;
            let link = doc()
                .create_element("a")?
                .dyn_into::<web_sys::HtmlAnchorElement>()?;
            link.set_download(file);
            link.set_href(&u);
            link.click();
            web_sys::Url::revoke_object_url(&u)?;
        }
        "save" => sheets::save().await?,
        _ => sheets::switch(&a, &el),
    }
    Ok(())
}
fn balance(value: &Value) {
    for el in elements("[data-balance]") {
        el.set_text_content(Some(&value.to_string()));
    }
}
fn refresh_balance() {
    if host("data-uid") != "0" {
        task(async {
            let data = request("points", "GET", Value::Null).await?;
            balance(&data["points"]);
            Ok(())
        })
    }
}
pub fn init() -> Outcome {
    refresh_balance();
    listen(&doc(), "click", |ev| {
        let button = target(&ev).and_then(|e| e.closest("button").ok().flatten());
        let popup = button.as_ref().and_then(|b| {
            b.get_attribute("data-disclosure")
                .filter(|_| b.get_attribute("aria-expanded").as_deref() != Some("true"))
        });
        for el in elements(".model-popup") {
            let _ = el
                .toggle_attribute_with_force("hidden", popup.as_deref() != Some(el.id().as_str()));
        }
        for el in elements("[data-disclosure]") {
            let _ = el.set_attribute(
                "aria-expanded",
                if el.get_attribute("data-disclosure") == popup {
                    "true"
                } else {
                    "false"
                },
            );
        }
        if let Some(b) = button {
            if let Some(preset) = b.get_attribute("data-preset") {
                if let Some(i) = input("#research-model") {
                    i.set_value(&preset)
                }
            }
            if let Some(value) = b.get_attribute("data-lang") {
                caption("#language", &value);
                if let Some(i) = input("#guidelines") {
                    i.set_value(&b.get_attribute("data-guide").unwrap_or_default())
                }
            }
            if let Some(key) = b.get_attribute("data-jump-research") {
                tab(&key)
            }
            if b.has_attribute("data-refresh-balance") {
                refresh_balance()
            }
        }
    })?;
    if let Some(i) = input("#sections") {
        listen(&i.clone(), "input", move |_| {
            caption("#section-count", &i.value())
        })?;
    }
    if host("data-menu") == "sheets" {
        sheets::load()
    }
    listen(&find("#research-config").unwrap(), "submit", |e| {
        e.prevent_default();
        if let Err(e) = start() {
            error(&e.as_string().unwrap_or_else(|| "连接失败".into()))
        }
    })?;
    sheets::init()?;
    listen(&doc(), "click", |e| {
        let Some(el) = target(&e).and_then(|e| e.closest("[data-tab],[data-task]").ok()?) else {
            return;
        };
        if let Some(k) = el.get_attribute("data-tab") {
            tab(&k)
        } else {
            error("");
            task(action(el))
        }
    })
}
