use super::*;
mod archive;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    DomParser, FormData, Headers, HtmlFormElement, RequestInit, Response, SupportedType,
};
thread_local! {
    static SAVING:Cell<bool>=const {Cell::new(false)};
}
fn state() -> Option<Value> {
    serde_json::from_str(&find("#study-support")?.get_attribute("data-state")?).ok()
}
fn notice(msg: &str, error: bool) {
    if let Some(el) = find("#study-status") {
        el.set_class_name(if error {
            "mt-3 text-sm font-medium text-red-800"
        } else {
            "mt-3 text-sm font-medium text-blue-800"
        });
        el.set_text_content(Some(msg));
        let _ = el.set_attribute("role", if error { "alert" } else { "status" });
    }
}
fn close_editor(reset: bool) {
    if let (Some(support), Some(editor)) =
        (find("#study-support"), find("[data-editor][data-open]"))
    {
        if reset && let Ok(Some(f)) = editor.query_selector("form") {
            f.unchecked_into::<HtmlFormElement>().reset();
            let _ = editor.remove_attribute("data-id");
            let _ = editor.remove_attribute("data-dirty");
        }
        let _ = support.append_child(&editor);
        let _ = editor.remove_attribute("data-open");
    }
    for b in elements(".tasks [aria-expanded=true]") {
        let _ = b.set_attribute("aria-expanded", "false");
    }
}
fn toggle(button: &Element, record: Option<&str>) -> Option<()> {
    let id = record
        .map(|action| action.replace('/', "-"))
        .unwrap_or_else(|| "edit-day".into());
    let editor = doc().get_element_by_id(&id)?;
    let open = editor.has_attribute("data-open");
    close_editor(false);
    if open {
        return None;
    }
    if record.is_some() {
        button.closest("li").ok()??.append_child(&editor).ok()?;
    } else {
        let header = button.closest("header").ok()??;
        header
            .parent_element()?
            .insert_before(&editor, header.next_sibling().as_ref())
            .ok()?;
    }
    editor.set_attribute("data-open", "").ok()?;
    button.set_attribute("aria-expanded", "true").ok()?;
    if let Some(el) = editor
        .query_selector("[data-early] h2, [data-question], select[name=outcome],input[placeholder='使用日常预算']")
        .ok()?
    {
        let _ = el.unchecked_into::<web_sys::HtmlElement>().focus();
    }
    Some(())
}
fn today() -> String {
    let local = js_sys::Date::new(&JsValue::from_f64(js_sys::Date::now() + 28800000.));
    format!(
        "{:04}-{:02}-{:02}",
        local.get_utc_full_year(),
        local.get_utc_month() + 1,
        local.get_utc_date()
    )
}
fn save_plan(s: &mut Value, date: &str, msg: &str) {
    if date != today() {
        let _ = win().location().reload();
        return;
    }
    save(s, "study-plan", &s["saved"], None, msg);
}
fn pause(s: &mut Value, date: &str) {
    let paused = s["paused"] == true;
    let mut items = Vec::new();
    for t in s["tasks"].as_array().into_iter().flatten() {
        if t["review"] == true || t["deferred"] == true {
            continue;
        }
        let mut item = json!({"id":t["id"],"minutes":t["minutes"]});
        if t["practice"] == true {
            item["practice"] = true.into()
        }
        if t["id"] == "custom" {
            item["title"] = t["title"].clone()
        }
        items.push(item)
    }
    let extra = &s["saved"]["snapshot"]["days"][date]["extra"];
    if !extra.is_null()
        && !items.iter().any(|t| t["id"] == "custom")
        && !s["completed"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|r| r["title"] == extra["title"])
    {
        items.insert(
            0,
            json!({"id":"custom","minutes":extra["minutes"],"title":extra["title"]}),
        )
    }
    let map = &mut s["saved"]["snapshot"]["pauses"];
    if paused {
        if let Some(m) = map.as_object_mut() {
            m.remove(date);
        }
        save_plan(s, date, "已恢复今日计划，后续安排已更新。");
    } else {
        map[date] = items.into();
        save_plan(s, date, "今日已暂停，未完成的任务已顺延。")
    }
}
fn submit(e: Event) -> Option<()> {
    e.prevent_default();
    if SAVING.get() {
        return None;
    }
    let f = target(&e)?.dyn_into::<HtmlFormElement>().ok()?;
    let data = FormData::new_with_form(&f).ok()?;
    let val = |k: &str| {
        data.get(k)
            .as_string()
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    let number = |k: &str| val(k).parse::<u32>().ok();
    let mut s = state()?;
    let date = s["date"].as_str()?.to_owned();
    if let Some(id) = f.get_attribute("data-regrade") {
        save(
            &s,
            "study-records",
            &json!({"type":"regrade","id":id}),
            Some(id),
            "批改已完成，复习计划已更新。",
        );
    } else if let Some(raw) = f.get_attribute("data-grade") {
        let mut entry: Value = serde_json::from_str(&raw).ok()?;
        entry["outcome"] = val("outcome").into();
        save(
            &s,
            "study-records",
            &json!({"type":"update", "id":entry["id"],
            "revision":entry["revision"], "entry":entry}),
            None,
            "自评已保存，复习计划已更新。",
        );
    } else if f.has_attribute("data-record") {
        let early = f.has_attribute("data-early");
        if early && today() != date {
            notice("日期已变化，请刷新后再记录。", true);
            return None;
        }
        let parent = f.parent_element()?;
        let id = parent.get_attribute("data-id").unwrap_or_else(|| {
            let uuid = win().crypto().expect("secure context").random_uuid();
            let uid = if early {
                format!("web:early_{}_{uuid}", val("planned"))
            } else {
                format!("web:{uuid}")
            };
            let _ = parent.set_attribute("data-id", &uid);
            uid
        });
        if data.has("unit") {
            if val("note").is_empty() {
                notice("请先填写回答。", true);
                return None;
            }
            save(
                &s,
                "study-records",
                &json!({"type":"answer","unit":val("unit"),"exam":data.has("exam"),
                    "variant":number("variant"),"entry":{"id":id,"date":val("date"),
                        "minutes":number("minutes"),"note":data.get("note").as_string()}}),
                Some(id),
                "回答已保存，AI 已批改并更新复习计划。",
            );
            return Some(());
        }
        let entry = json!({"id":id,"recordedAt":js_sys::Date::now() as u64,"date":val("date"),"track":val("track"),
            "title":val("title"),"minutes":number("minutes"),"note":val("note"),"outcome":val("outcome"),"review":data.has("review")});
        let final_id = (!early
            && entry["date"] == date
            && date == today()
            && s["tasks"].as_array()?.len() == 1)
            .then_some(id);
        let message = if early {
            "已计入今天的学习记录，后续计划已更新。".to_owned()
        } else {
            "学习已记录，后续安排已更新。".into()
        };
        save(
            &s,
            "study-records",
            &json!({"type":"create","entry":entry}),
            final_id,
            &message,
        )
    } else {
        let title = val("extra-title");
        let extra =
            (!title.is_empty()).then(|| json!({"title":title,"minutes":number("extra-minutes")}));
        s["saved"]["snapshot"]["days"][&date] = json!({"minutes":number("minutes"),"extra":extra,"focus":val("focus"),"mode":val("mode")});
        save_plan(&mut s, &date, "已保存当天的安排，后续计划已更新。")
    }
    Some(())
}
fn save(s: &Value, route: &str, data: &Value, confirmed: Option<String>, message: &str) {
    if SAVING.replace(true) {
        return;
    }
    let grading = data["type"] == "answer" || data["type"] == "regrade";
    let focus = if grading {
        notice("正在批改，请稍候…", false);
        "answer-feedback".to_string()
    } else {
        data["entry"]["date"]
            .as_str()
            .filter(|date| {
                s["upcoming"]
                    .as_array()
                    .is_some_and(|days| days.iter().any(|d| d["date"].as_str() == Some(*date)))
            })
            .map(|date| format!("forecast-{date}"))
            .unwrap_or_else(|| "day-plan-heading".into())
    };
    let owner = s["owner"].to_string();
    let msg = message.to_owned();
    let payload = data.to_string();
    let path = format!("/api/admin/{route}");
    for el in elements(".tasks fieldset:not(:disabled),.tasks button:not(:disabled)") {
        let _ = el.set_attribute("data-saving", "");
        let _ = el.set_attribute("disabled", "");
    }
    spawn_local(async move {
        let result = async {
            let init = RequestInit::new();
            let headers = Headers::new()?;
            headers.set("content-type", "application/json")?;
            headers.set("x-study-owner", &owner)?;
            init.set_headers(&headers);
            init.set_method(if path.ends_with("plan") {
                "PUT"
            } else {
                "POST"
            });
            init.set_body(&JsValue::from_str(&payload));
            let response: Response = JsFuture::from(win().fetch_with_str_and_init(&path, &init))
                .await?
                .dyn_into()?;
            if response.status() == 401 {
                let _ = win().location().reload();
                return Ok(());
            }
            if !response.ok() {
                let error = JsFuture::from(response.json()?).await?;
                let text = js_sys::Reflect::get(&error, &"error".into())?
                    .as_string()
                    .unwrap_or_else(|| "保存失败，请重试。".into());
                notice(&text, true);
                if response.status() == 409
                    && let (Some(status), Ok(btn)) =
                        (find("#study-status"), doc().create_element("button"))
                {
                    btn.set_text_content(Some("重新读取计划"));
                    btn.set_class_name("ml-3 text-blue-700");
                    btn.set_attribute("data-action", "reload")?;
                    status.append_child(&btn)?;
                }
                return Ok(());
            }
            let failed_grade = if grading {
                let result = JsFuture::from(response.json()?).await?;
                js_sys::Reflect::get(&result, &"graded".into())?.as_bool() != Some(true)
            } else {
                false
            };
            let standalone = find("[data-course-page]").is_some();
            if refresh(&owner, confirmed, None).await.is_err() {
                let _ = win().location().reload();
                return Ok(());
            }
            if standalone && let Ok(history) = win().history() {
                let _ = history.replace_state_with_url(&JsValue::NULL, "", Some("/study"));
            }
            notice(
                if failed_grade {
                    "回答已保存，AI 暂未评分，可重新批改或自评。"
                } else {
                    &msg
                },
                false,
            );
            if let Some(heading) = doc().get_element_by_id(&focus) {
                let _ = heading.unchecked_into::<web_sys::HtmlElement>().focus();
            }
            Ok::<_, JsValue>(())
        }
        .await;
        if result.is_err() {
            notice("服务暂不可用，请重试。", true)
        }
        for el in elements("[data-saving]") {
            let _ = el.remove_attribute("disabled");
            let _ = el.remove_attribute("data-saving");
        }
        SAVING.set(false);
    })
}
fn idle() -> bool {
    !doc().hidden()
        && !SAVING.get()
        && find("[data-course-page], [data-open], [data-dirty], #study-history[open], .tasks details[open], [data-confetti]").is_none()
}
fn sync() {
    thread_local! {static READING:Cell<bool>=const {Cell::new(false)};}
    if !idle() {
        return;
    }
    let Some(previous) = find(".tasks") else {
        return;
    };
    let Some(s) = state() else { return };
    if READING.replace(true) {
        return;
    }
    spawn_local(async move {
        let owner = s["owner"].to_string();
        if let Err(e) = refresh(&owner, None, Some(previous)).await {
            if matches!(e.as_string().as_deref(), Some("owner" | "session")) {
                let _ = win().location().reload();
            }
        }
        READING.set(false)
    });
}
async fn refresh(
    owner: &str,
    confirmed: Option<String>,
    previous: Option<Element>,
) -> Result<(), JsValue> {
    let init = RequestInit::new();
    let headers = Headers::new()?;
    if let Some(id) = confirmed {
        headers.set("x-study-confirmed", &id)?;
    }
    init.set_headers(&headers);
    let response: Response = JsFuture::from(win().fetch_with_str_and_init("/study", &init))
        .await?
        .dyn_into()?;
    if response.redirected() || response.status() == 401 {
        return Err("session".into());
    }
    if !response.ok() {
        return Err("unavailable".into());
    }
    let text = JsFuture::from(response.text()?)
        .await?
        .as_string()
        .ok_or("html")?;
    let page = DomParser::new()?.parse_from_string(&text, SupportedType::TextHtml)?;
    let next = page.query_selector(".tasks")?.ok_or("tasks")?;
    let serialized = next
        .query_selector("#study-support")?
        .and_then(|s| s.get_attribute("data-state"))
        .ok_or("missing")?;
    let updated: Value = serde_json::from_str(&serialized).map_err(|_| "state")?;
    if updated["owner"].to_string() != owner {
        return Err("owner".into());
    }
    if let Some(old) = previous
        && (!idle() || find(".tasks") != Some(old) || state().as_ref() == Some(&updated))
    {
        return Ok(());
    }
    if let Some(dialog) = find("#study-history") {
        dialog.remove()
    }
    let old = find(".tasks").ok_or("detached")?;
    old.parent_node()
        .ok_or("parent")?
        .replace_child(&next, &old)?;
    if let Some(fetti) = find("[data-confetti]") {
        let clear = Closure::once_into_js(move || fetti.remove());
        win().set_timeout_with_callback_and_timeout_and_arguments_0(clear.unchecked_ref(), 3500)?;
    }
    Ok(())
}
fn click(e: Event) -> Option<()> {
    if let Some(url) = target(&e)?
        .closest("#study-history [data-entry]")
        .ok()?
        .and_then(|el| el.get_attribute("data-entry"))
    {
        go(&url);
        return Some(());
    }
    let b = target(&e)?.closest("[data-action]").ok()??;
    let action = b.get_attribute("data-action")?;
    if SAVING.get() {
        return None;
    }
    let mut s = state()?;
    let date = s["date"].as_str()?.to_owned();
    match action.as_str() {
        "proposal" => {
            proposal(s, b);
        }
        "accept-plan" => {
            let result: Value = serde_json::from_str(&b.get_attribute("data-result")?).ok()?;
            if result["saved"] != s["saved"] {
                notice("计划已变化，请重新生成建议。", true);
                return None;
            }
            for change in result["changes"].as_array()? {
                let key = change["date"].as_str()?;
                s["saved"]["snapshot"]["days"][key] = change["day"].clone()
            }
            save_plan(&mut s, &date, "已应用计划调整。");
        }
        "history" => {
            let dialog = find("#study-history")?
                .dyn_into::<HtmlDialogElement>()
                .ok()?;
            find(".shell")?.append_child(&dialog).ok()?;
            dialog.show_modal().ok()?;
            archive::init(&dialog, &s["owner"]);
        }
        a if a.starts_with("archive/") => archive::switch(&a[8..]),
        "more-history" => archive::more(),
        "close-history" => find("#study-history")?
            .dyn_into::<HtmlDialogElement>()
            .ok()?
            .close(),
        "edit" => {
            toggle(&b, None);
        }
        "cancel" => {
            let old = find(".tasks [aria-expanded=true]");
            close_editor(true);
            if let Some(btn) = old {
                let _ = btn.unchecked_into::<web_sys::HtmlElement>().focus();
            }
        }
        "pause" => pause(&mut s, &date),
        "reset-day" => {
            s["saved"]["snapshot"]["days"]
                .as_object_mut()?
                .remove(&date);
            save_plan(&mut s, &date, "已恢复当天的日常安排。")
        }
        "reload" => {
            let _ = win().location().reload();
        }
        a if a.starts_with("record/") || a.starts_with("early/") => {
            toggle(&b, Some(a));
        }
        "home" => go("/study"),
        "notes" => go("/notes?overview"),
        "bank" => go("/study?view=bank"),
        "practice" => go("/study?view=practice"),
        "mistakes" => go("/study?view=mistakes"),
        a if a.starts_with("practice/") => go("/study?view=practice"),
        _ => {}
    }
    Some(())
}
pub fn init() -> Result<(), JsValue> {
    listen(&doc(), "visibilitychange", |_| sync())?;
    listen(&win(), "online", |_| sync())?;
    let timer = Closure::wrap(Box::new(sync) as Box<dyn FnMut()>);
    win().set_interval_with_callback_and_timeout_and_arguments_0(
        timer.as_ref().unchecked_ref(),
        60000,
    )?;
    timer.forget();
    listen(&doc(), "submit", |e| {
        submit(e);
    })?;
    listen(&doc(), "click", |e| {
        click(e);
    })?;
    listen(&doc(), "input", |e| {
        if let Some(editor) = find("[data-open]") {
            let _ = editor.set_attribute("data-dirty", "");
        }
        if !target(&e).is_some_and(|t| t.id() == "history-search") {
            return;
        }
        archive::filter()
    })
}
fn proposal(s: Value, b: Element) {
    let instruction = find("#proposal-question")
        .and_then(|t| t.dyn_into::<web_sys::HtmlTextAreaElement>().ok())
        .map(|t| t.value())
        .unwrap_or_default();
    let date = input("#proposal-date")
        .map(|i| i.value())
        .unwrap_or_default();
    show("[data-action=accept-plan]", false);
    if instruction.trim().is_empty() || date.is_empty() {
        return caption("#proposal-info", "请选择日期并填写问题。");
    }
    let _ = b.set_attribute("disabled", "");
    caption("#proposal-info", "正在读取计划…");
    spawn_local(async move {
        let result: Result<(), JsValue> = async {
            let r = account::request(
                "/api/admin/study-plan/ai",
                "POST",
                &json!({"instruction":instruction,"date":date,"snapshot":s["saved"]["snapshot"]}),
                None,
            )
            .await?;
            let v = account::data(&r).await?;
            if !r.ok() {
                return Err(v["error"].as_str().unwrap_or("生成失败").into());
            }
            let p = &v["proposal"];
            let changes = p["changes"].as_array().ok_or("建议格式无效")?;
            let mut lines = vec![p["explanation"].as_str().unwrap_or_default().to_string()];
            for row in changes {
                let day = &row["day"];
                let minutes = day["minutes"]
                    .as_u64()
                    .map(|n| format!("{n} 分钟"))
                    .unwrap_or_else(|| "默认时长".into());
                let mode = match day["mode"].as_str() {
                    Some("busy") => "忙碌",
                    Some("rest") => "休息",
                    _ => "正常",
                };
                let focus = match day["focus"].as_str() {
                    Some("backend") => "Java 后端",
                    Some("algorithm") => "算法",
                    Some("hardware") => "硬件",
                    Some("project") => "项目",
                    Some("ai") => "AI",
                    _ => "均衡",
                };
                let extra = day["extra"]["title"].as_str().unwrap_or_default();
                lines.push(format!(
                    "{} · {minutes} · {mode} · {focus} {extra}",
                    row["date"].as_str().unwrap_or_default()
                ))
            }
            caption("#proposal-info", &lines.join("\n"));
            if !changes.is_empty() {
                let button = find("[data-action=accept-plan]").ok_or("页面已变化")?;
                button.set_attribute(
                    "data-result",
                    &json!({"saved":s["saved"],"changes":changes}).to_string(),
                )?;
                show("[data-action=accept-plan]", true)
            }
            Ok(())
        }
        .await;
        let _ = b.remove_attribute("disabled");
        if let Err(e) = result {
            caption(
                "#proposal-info",
                &e.as_string().unwrap_or_else(|| "请求失败，请重试。".into()),
            )
        }
    })
}
