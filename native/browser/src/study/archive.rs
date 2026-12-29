use super::*;
use maud::html;
use std::collections::BTreeMap;

thread_local! {static LIMIT:Cell<usize>=const{Cell::new(20)};}
pub fn more() {
    LIMIT.set(LIMIT.get() + 20);
    refresh()
}
pub fn filter() {
    LIMIT.set(20);
    refresh()
}
fn refresh() {
    let tab = find("#study-history .switches [aria-pressed=true]")
        .and_then(|b| b.get_attribute("data-action"))
        .unwrap_or_default();
    let query = input("#history-search")
        .map(|i| i.value().trim().to_lowercase())
        .unwrap_or_default();
    let mut count = 0;
    for section in elements("#study-history [data-log]") {
        if section.get_attribute("data-log").as_deref() != tab.strip_prefix("archive/") {
            let _ = section.set_attribute("hidden", "");
            continue;
        }
        let all = section
            .get_attribute("data-day")
            .unwrap_or_default()
            .contains(&query);
        let mut hits = 0usize;
        if let Ok(nodes) =
            section.query_selector_all("[data-entry],.log,details:not([data-questions])")
        {
            for i in 0..nodes.length() {
                let Some(el) = nodes.get(i).and_then(|n| n.dyn_into::<Element>().ok()) else {
                    continue;
                };
                let matches = all
                    || el
                        .text_content()
                        .unwrap_or_default()
                        .to_lowercase()
                        .contains(&query)
                    || el
                        .get_attribute("data-extra")
                        .is_some_and(|v| v.to_lowercase().contains(&query));
                let _ = el.toggle_attribute_with_force("hidden", !matches);
                hits += usize::from(matches)
            }
        }
        let stats = section.query_selector("h3 span").ok().flatten();
        if let Some(el) = &stats {
            let _ = el.toggle_attribute_with_force("hidden", !all);
        }
        let hit = hits > 0 || stats.is_some() && all;
        let _ = section.toggle_attribute_with_force("hidden", !hit || count >= LIMIT.get());
        count += usize::from(hit);
        if let Ok(Some(details)) = section.query_selector("[data-questions]") {
            let _ =
                details.toggle_attribute_with_force("open", !query.is_empty() || stats.is_none());
            if let Ok(Some(el)) = details.query_selector("summary") {
                el.set_text_content(Some(&format!("当天新增 {hits} 道题")))
            }
        }
    }
    let found = count > 0;
    show("#history-more", count > LIMIT.get());
    caption(
        "#no-history-results",
        if query.is_empty() {
            "暂无历史记录。"
        } else {
            "没有匹配的记录。"
        },
    );
    show(
        "#no-history-results",
        !found && find("#history-info:not([hidden])").is_none(),
    );
}
pub fn switch(tab: &str) {
    for b in elements("#study-history .switches button") {
        let _ = b.set_attribute(
            "aria-pressed",
            if b.get_attribute("data-action").as_deref() == Some(&format!("archive/{tab}")) {
                "true"
            } else {
                "false"
            },
        );
    }
    if let Some(search) = input("#history-search") {
        search.set_value("")
    }
    filter()
}
fn field<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
fn rows(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
async fn load(dialog: &Element, uid: &Value) -> Result<(), JsValue> {
    let r = account::request(
        "/api/admin/desk-sync",
        "POST",
        &json!({"owner":uid,"type":"history","archive":true}),
        Some(&uid.to_string()),
    )
    .await?;
    if !r.ok() {
        return Err("history".into());
    }
    let v = account::data(&r).await?;
    if find("#study-history").as_ref() != Some(dialog) {
        return Ok(());
    }
    let list = find("#history-more").ok_or("dialog")?;
    let mut dates = BTreeMap::<&str, Vec<&Value>>::new();
    for n in rows(&v["notes"]) {
        dates.entry(field(n, "date")).or_default().push(n)
    }
    let mut questions = BTreeMap::<&str, Vec<&Value>>::new();
    for q in rows(&v["questions"]) {
        questions.entry(field(q, "date")).or_default().push(q)
    }
    let mut stats = BTreeMap::new();
    for p in rows(&v["practice"]) {
        let day = field(p, "day");
        questions.entry(day).or_default();
        stats.insert(day, p);
    }
    let markup = html! {
    @for (day,items) in dates.iter().rev(){
    section data-log="notes" data-day=(day) hidden{h3{(day)" · 更新"}
    @for n in items{button data-extra=(field(n,"folder")) data-entry=(format!("/notes?id={}",field(n,"id"))){span{(n["title"].as_str().filter(|s|!s.is_empty()).unwrap_or("未命名笔记"))}"↗"}}
    }}
    @for (day,items) in questions.iter().rev(){
    section data-log="questions" data-day=(day) hidden{h3{(day)@if let Some(s)=stats.get(day){span{"刷题 "(s["count"])" 道 · 答对 "(s["correct"])" 道"}}}
    @if !items.is_empty(){details data-questions="" data-stats[stats.contains_key(day)]{
    summary{"当天新增 "(items.len())" 道题"}
    @for q in items{button data-extra=(format!("{} {} {}",field(q,"c"),field(q,"project"),field(q,"a"))) data-entry=(format!("/study/questions?id={}",field(q,"id"))){span{@if q["archived"]==true{"已归档 · "}(q["q"].as_str().filter(|s|!s.is_empty()).unwrap_or("图片题"))}"↗"}}
    }}
    }}
    };
    list.insert_adjacent_html("beforebegin", &markup.into_string())?;
    for review in rows(&v["reviews"]) {
        let day = field(review, "date");
        let a = &review["analysis"];
        let block = html! {details{summary{"晚间复盘"}@if a.is_null(){p{"当天没有复盘内容。"}}@else{
        p{(field(a,"summary"))}@for (k,label) in [("blockers","待巩固"),("nextSteps","下一步")]{@for s in rows(&a[k]).iter().filter_map(Value::as_str){p{(label)" · "(s)}}}
        }}};
        let tasks = elements("#study-history [data-log=tasks]");
        if let Some(section) = tasks
            .iter()
            .find(|s| s.get_attribute("data-day").as_deref() == Some(day))
        {
            section.insert_adjacent_html("beforeend", &block.into_string())?
        } else {
            let item =
                html! {section data-log="tasks" data-day=(day){h3{(day)}(block)}}.into_string();
            if let Some(el) = tasks.iter().find(|e| {
                e.get_attribute("data-day")
                    .is_some_and(|s| s.as_str() < day)
            }) {
                el.insert_adjacent_html("beforebegin", &item)?
            } else {
                list.insert_adjacent_html("beforebegin", &item)?
            }
        }
    }
    Ok(())
}
pub fn init(dialog: &HtmlDialogElement, uid: &Value) {
    if dialog.has_attribute("data-loaded") {
        return;
    }
    let _ = dialog.set_attribute("data-loaded", "true");
    let uid = uid.clone();
    let d: Element = dialog.clone().unchecked_into();
    caption("#history-info", "正在读取历史记录…");
    show("#history-info", true);
    switch("tasks");
    spawn_local(async move {
        let result = load(&d, &uid).await;
        if find("#study-history").as_ref() != Some(&d) {
            return;
        }
        if result.is_err() {
            let _ = d.remove_attribute("data-loaded");
            caption("#history-info", "部分历史记录未能加载。请重新打开重试。")
        } else {
            show("#history-info", false)
        }
        filter()
    });
}
