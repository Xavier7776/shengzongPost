use super::*;
pub(super) mod ocr;
mod transfer;
use std::cell::RefCell;
thread_local! {
 static DRAFT:RefCell<Value>=const{RefCell::new(Value::Null)};
 static BUSY:Cell<bool>=const{Cell::new(false)};
 static ORDER:RefCell<Vec<usize>>=const{RefCell::new(Vec::new())};
 static POS:Cell<usize>=const{Cell::new(0)};
}
fn form() -> Outcome<HtmlDialogElement> {
    el("#question-form")?.dyn_into().map_err(Into::into)
}
fn item(e: &Element) -> Value {
    serde_json::from_str(&attr(e, "data-item")).unwrap_or_default()
}
fn pressed(s: &str, k: &str) -> String {
    find(s).map(|e| attr(&e, k)).unwrap_or_default()
}
fn group(i: &Value, key: &str) -> bool {
    if i["archived"] == true {
        return key == "archived";
    }
    match key {
        "fav" => i["fav"] == true,
        "mistakes" => i["mistakes"] != 0,
        "archived" => false,
        _ => true,
    }
}
fn reveal(article: &Element, on: bool) {
    set(article, "data-open", on);
    if let Ok(Some(b)) = article.query_selector("header button") {
        set(&b, "aria-expanded", on)
    }
    if let Ok(Some(a)) = article.query_selector(".answer") {
        visible(&a, on)
    }
    caption(
        "[data-bank=reveal]",
        if on { "收起答案" } else { "查看答案" },
    )
}
fn refresh(reset: bool) {
    if experiment() {
        let records = elements("[data-item]");
        let n = records.len();
        if n == 0 {
            return;
        }
        if reset {
            POS.set(0)
        }
        ORDER.replace((0..n).collect());
        let index = POS.get().min(n - 1);
        for (i, r) in records.iter().enumerate() {
            visible(r, i == index)
        }
        for (i, r) in elements("[data-jump]").iter().enumerate() {
            set(r, "aria-pressed", i == index)
        }
        for (k, off) in [("prev", index == 0), ("next", index + 1 == n)] {
            if let Some(b) = find(&format!("[data-bank={k}]")) {
                let _ = b.toggle_attribute_with_force("disabled", off);
            }
        }
        for s in ["#position", "#experiment-count"] {
            caption(s, &format!("{} / {n}", index + 1))
        }
        if let Some(r) = find(".reader") {
            r.set_scroll_top(0)
        }
        directory(false);
        return;
    }
    let Some(host) = find("#bank-host") else {
        return;
    };
    let mode = attr(&host, "data-layout");
    let list = mode == "list";
    let practice = attr(&host, "data-practice") == "true";
    let group_key = pressed("[data-group][aria-pressed=true]", "data-group");
    let q = value("#question-search").to_lowercase();
    let project = value("#by-project");
    let cat = value("#by-c");
    let articles = elements("[data-item]");
    let records: Vec<_> = articles.iter().map(item).collect();
    let toc = elements("[data-jump]");
    for b in elements("[data-group]") {
        let key = attr(&b, "data-group");
        if let Ok(Some(s)) = b.query_selector("span") {
            s.set_text_content(Some(
                &records
                    .iter()
                    .filter(|i| group(i, &key))
                    .count()
                    .to_string(),
            ))
        }
    }
    if reset {
        let mut indices: Vec<_> = records
            .iter()
            .enumerate()
            .filter_map(|(idx, i)| {
                (group(i, &group_key)
                    && (project.is_empty() || i["project"] == project)
                    && (cat.is_empty() || i["c"] == cat)
                    && ["q", "a"].iter().any(|k| {
                        i[*k]
                            .as_str()
                            .unwrap_or_default()
                            .to_lowercase()
                            .contains(&q)
                    }))
                .then_some(idx)
            })
            .collect();
        if practice {
            for i in (1..indices.len()).rev() {
                indices.swap(i, (js_sys::Math::random() * (i + 1) as f64) as usize)
            }
        }
        ORDER.replace(indices);
        POS.set(0)
    }
    let order = ORDER.with_borrow(Clone::clone);
    let active = order.get(POS.get()).copied();
    let mut matched = vec![false; articles.len()];
    for idx in &order {
        matched[*idx] = true
    }
    for (idx, a) in articles.iter().enumerate() {
        let current = Some(idx) == active;
        visible(a, if list { matched[idx] } else { current });
        if let Some(b) = toc.get(idx) {
            visible(b, matched[idx]);
            set(b, "aria-pressed", current)
        }
        a.set_class_name(if list { "row" } else { "card" });
        if let Ok(Some(t)) = a.query_selector(".cover .prose") {
            visible(&t, !list)
        }
        if let Ok(Some(t)) = a.query_selector("header>button") {
            visible(&t, list)
        }
        reveal(a, false)
    }
    show(".toc", mode == "split");
    show(".pager", !list && active.is_some());
    show("#no-results", order.is_empty());
    show("[data-bank=expand]", list);
    show(".filters", !practice);
    show(".tabs", !practice);
    caption(
        "[data-bank=practice]",
        if practice {
            "退出刷题"
        } else {
            "刷题模式"
        },
    );
    caption("#position", &format!("{} / {}", POS.get() + 1, order.len()));
    for b in elements("[data-mode]") {
        set(&b, "aria-pressed", attr(&b, "data-mode") == mode)
    }
}
fn thumbs() -> Outcome<()> {
    for side in ["q", "a"] {
        let area = el(&format!("#thumbs-{side}"))?;
        area.set_text_content(None);
        let images = DRAFT.with_borrow(|i| i["images"][side].clone());
        for (idx, url) in images.as_array().into_iter().flatten().enumerate() {
            let b = doc().create_element("button")?;
            set(&b, "title", "移除配图");
            set(&b, "data-remove", idx);
            set(&b, "data-side", side);
            let img = doc().create_element("img")?;
            set(&img, "src", url.as_str().unwrap_or_default());
            b.append_child(&img)?;
            area.append_child(&b)?;
        }
    }
    Ok(())
}
async fn edit(article: Option<Element>) -> Outcome<()> {
    let mut i = article
        .as_ref()
        .map(item)
        .unwrap_or_else(|| json!({"q":"","a":"","c":"","project":"","revision":0}));
    let new = i["revision"] == 0;
    if new {
        i["id"] = json!(uuid()?)
    }
    i["images"] = if new || (i["qCount"] == 0 && i["aCount"] == 0) {
        json!({"q":[],"a":[]})
    } else {
        let url = format!(
            "/api/admin/questions?id={}&revision={}",
            i["id"].as_str().unwrap_or_default(),
            i["revision"]
        );
        let r = account::request(&url, "GET", &Value::Null, None).await?;
        if !r.ok() {
            return Err("图片已变更，请刷新后再试。".into());
        }
        account::data(&r).await?
    };
    for (s, k) in [
        ("#q", "q"),
        ("#a", "a"),
        ("#category", "c"),
        ("#project", "project"),
    ] {
        assign(s, i[k].as_str().unwrap_or_default())
    }
    ocr::reset();
    DRAFT.replace(i);
    ocr::available();
    thumbs()?;
    notify("");
    caption(
        "#editor-title",
        match (experiment(), new) {
            (true, true) => "添加实验记录",
            (true, false) => "编辑实验记录",
            (false, true) => "添加题目",
            _ => "编辑题目",
        },
    );
    show("[data-bank=again]", new);
    let f = form()?;
    if !f.open() {
        f.show_modal()?
    }
    el("#q")?.dyn_into::<web_sys::HtmlElement>()?.focus()
}
async fn paste_images(side: String) -> Outcome<()> {
    use wasm_bindgen_futures::JsFuture;
    let clipboard = win().navigator().clipboard();
    if js_sys::Reflect::get(&clipboard, &"read".into())?.is_undefined() {
        return Err("请在输入框中使用粘贴快捷键".into());
    }
    let items = JsFuture::from(clipboard.read())
        .await
        .map_err(|_| "无法读取剪贴板，请检查浏览器权限")?;
    let mut files = Vec::new();
    for entry in js_sys::Array::from(&items).iter() {
        let item = entry.dyn_into::<web_sys::ClipboardItem>()?;
        let Some(mime) = item
            .types()
            .iter()
            .filter_map(|v| v.as_string())
            .find(|s| matches!(s.as_str(), "image/png" | "image/jpeg" | "image/webp"))
        else {
            continue;
        };
        let blob = JsFuture::from(item.get_type(&mime)).await?;
        let parts = js_sys::Array::of1(&blob);
        let opts = web_sys::FilePropertyBag::new();
        opts.set_type(&mime);
        files.push(File::new_with_blob_sequence_and_options(
            &parts,
            "clipboard",
            &opts,
        )?);
    }
    if files.is_empty() {
        return Err("剪贴板中没有支持的图片".into());
    }
    ocr::add(files, side)
}
async fn action(b: Element) -> Outcome<()> {
    let host = el("#bank-host")?;
    let article = b.closest("[data-item]")?;
    if let Some(idx) = b
        .get_attribute("data-remove")
        .and_then(|s| s.parse::<usize>().ok())
    {
        DRAFT.with_borrow_mut(|i| {
            if let Some(a) = i["images"][attr(&b, "data-side")].as_array_mut()
                && idx < a.len()
            {
                a.remove(idx);
            }
        });
        ocr::reset();
        ocr::available();
        return thumbs();
    }
    if let Some(v) = b.get_attribute("data-group") {
        for e in elements("[data-group]") {
            set(&e, "aria-pressed", attr(&e, "data-group") == v)
        }
        refresh(true);
        return Ok(());
    }
    if let Some(v) = b.get_attribute("data-mode") {
        set(&host, "data-layout", v);
        refresh(true);
        return Ok(());
    }
    if let Some(idx) = b
        .get_attribute("data-jump")
        .and_then(|s| s.parse::<usize>().ok())
    {
        POS.set(
            ORDER.with_borrow(|order| order.iter().position(|v| *v == idx).unwrap_or_default()),
        );
        refresh(false);
        return Ok(());
    }
    let cmd = attr(&b, "data-bank");
    match cmd.as_str() {
        "add" | "edit" => {
            let category = if experiment() {
                find("[data-item]:not([hidden])")
                    .map(|n| item(&n)["c"].as_str().unwrap_or("").to_string())
            } else {
                None
            };
            edit(article).await?;
            if cmd == "add"
                && let Some(c) = category
            {
                assign("#category", &c)
            }
        }
        "toc" => directory(attr(&host, "data-directory") != "true"),
        "close-zoom" => el("#picture-zoom")?
            .dyn_into::<HtmlDialogElement>()?
            .close(),
        "export" => transfer::export().await?,
        "import" => {
            let i = input("#question-import").ok_or("选择文件")?;
            i.set_value("");
            i.click()
        }
        "paste-image" => paste_images(attr(&b, "data-side")).await?,
        "insert-image" => {
            el(&format!("#{}-files", attr(&b, "data-side")))?
                .dyn_into::<web_sys::HtmlInputElement>()?
                .click();
        }
        "format" => {
            let (q, a) = (value("#q"), value("#a"));
            let r = account::request(
                "/api/admin/questions/format",
                "POST",
                &json!({"q":q,"a":a}),
                None,
            )
            .await?;
            let result = account::data(&r).await?;
            if !r.ok() {
                return Err(result["error"].as_str().unwrap_or("排版失败").into());
            }
            if q == value("#q")
                && a == value("#a")
                && win().confirm_with_message("使用排版后的文字？")?
            {
                for k in ["q", "a"] {
                    assign(&format!("#{k}"), result[k].as_str().unwrap_or(""))
                }
            }
        }
        "cancel" => form()?.close(),
        "save" | "again" => {
            let mut i = DRAFT.with_borrow(Clone::clone);
            i["q"] = json!(value("#q"));
            i["a"] = json!(value("#a"));
            i["c"] = json!(value("#category"));
            i["project"] = if attr(&host, "data-exp") == "true" {
                json!("实验结果对比")
            } else {
                json!(value("#project"))
            };
            post(
                true,
                json!({"type":"save","item":i,"revision":i["revision"],"id":i["id"]}),
            )
            .await?;
            if cmd == "again" {
                edit(None).await?;
                set(&host, "data-stale", true)
            } else {
                if experiment() {
                    go(&format!(
                        "/study/questions/experiments?id={}",
                        i["id"].as_str().unwrap_or_default()
                    ))
                } else {
                    win().location().reload()?
                }
            }
        }
        "practice" => {
            let active = attr(&host, "data-practice") != "true";
            set(&host, "data-practice", active);
            set(&host, "data-layout", if active { "card" } else { "list" });
            refresh(true)
        }
        "expand" => {
            let on = find("[data-item]:not([hidden])[data-open=false]").is_some();
            for e in elements("[data-item]:not([hidden])") {
                reveal(&e, on)
            }
            b.set_text_content(Some(if on { "全部收起" } else { "全部展开" }))
        }
        "toggle" | "reveal" => {
            if let Some(a) = article.or_else(|| find("[data-item]:not([hidden])")) {
                reveal(&a, attr(&a, "data-open") != "true")
            }
        }
        "next" | "prev" => {
            let n = ORDER.with_borrow(Vec::len).max(1);
            POS.set((POS.get() + if cmd == "next" { 1 } else { n - 1 }) % n);
            refresh(false)
        }
        "fav" | "archive" | "delete" | "mistake" | "mastered" => {
            let a = article.ok_or("请先选择题目")?;
            let mut i = item(&a);
            if cmd == "delete" && !win().confirm_with_message("确定删除这道题？")? {
                return Ok(());
            }
            let op = match cmd.as_str() {
                "fav" => {
                    i["fav"] = json!(i["fav"] != true);
                    "mark"
                }
                "archive" => {
                    i["archived"] = json!(i["archived"] != true);
                    "mark"
                }
                other => other,
            };
            let r=post(true,json!({"type":op,"id":i["id"],"revision":i["revision"],"fav":i["fav"],"archived":i["archived"],"recordPractice":attr(&host,"data-practice")=="true"})).await?;
            if cmd == "delete" {
                win().location().reload()?;
                return Ok(());
            }
            i["revision"] = r["revision"].clone();
            if cmd == "mistake" {
                i["mistakes"] = json!(i["mistakes"].as_u64().unwrap_or(0) + 1)
            }
            if cmd == "mastered" {
                i["mistakes"] = json!(0)
            }
            set(&a, "data-item", &i);
            if let Some(count) = a.query_selector("[data-count]")? {
                count.set_text_content(Some(&if i["mistakes"] == 0 {
                    String::new()
                } else {
                    format!(" · 错 {} 次", i["mistakes"])
                }));
            }
            for image in elements(&format!(
                "[data-index='{}'] [data-picture]",
                attr(&a, "data-index")
            )) {
                set(
                    &image,
                    "src",
                    format!(
                        "/api/admin/questions?id={}&revision={}&side={}&index={}",
                        i["id"].as_str().unwrap_or_default(),
                        i["revision"],
                        attr(&image, "data-side"),
                        attr(&image, "data-picture")
                    ),
                );
            }
            if op == "mark" {
                set(
                    &b,
                    "aria-pressed",
                    &i[if cmd == "fav" { "fav" } else { "archived" }],
                )
            }
            if attr(&host, "data-practice") == "true" && op != "mark" {
                POS.set((POS.get() + 1) % ORDER.with_borrow(Vec::len).max(1))
            }
            refresh(
                cmd == "archive"
                    || pressed("[data-group][aria-pressed=true]", "data-group") != "all",
            );
        }
        _ => {}
    }
    Ok(())
}
fn experiment() -> bool {
    find("#bank-host").is_some_and(|h| attr(&h, "data-exp") == "true")
}
fn directory(on: bool) {
    if let Some(h) = find("#bank-host") {
        set(&h, "data-directory", on)
    }
    if let Some(b) = find("[data-bank=toc]") {
        set(&b, "aria-expanded", on);
        b.set_text_content(Some(if on { "返回正文" } else { "实验目录" }))
    }
}
pub fn init() -> Outcome<()> {
    transfer::init()?;
    listen(&doc(), "click", |e| {
        if let Some(img) = target(&e).filter(|t| t.has_attribute("data-picture")) {
            run(async move {
                set(&el("#picture-zoom img")?, "src", attr(&img, "src"));
                el("#picture-zoom")?
                    .dyn_into::<HtmlDialogElement>()?
                    .show_modal()
            })
        }
    })?;
    let host = el("#bank-host")?;
    if attr(&host, "data-practice") == "true" {
        set(&host, "data-layout", "card")
    }
    if attr(&host, "data-mistakes") == "true" {
        for e in elements("[data-group]") {
            set(&e, "aria-pressed", attr(&e, "data-group") == "mistakes")
        }
    }
    refresh(true);
    if let Ok(query) = web_sys::UrlSearchParams::new_with_str(&win().location().search()?)
        && let Some(id) = query.get("id")
        && let Some(a) = elements("[data-item]")
            .into_iter()
            .find(|a| item(a)["id"] == id)
    {
        if item(&a)["archived"] == true {
            for e in elements("[data-group]") {
                set(&e, "aria-pressed", attr(&e, "data-group") == "archived")
            }
            refresh(true)
        }
        if experiment() {
            POS.set(attr(&a, "data-index").parse().unwrap_or_default());
            refresh(false)
        } else {
            reveal(&a, true);
            a.scroll_into_view()
        }
    }
    ocr::init()?;
    listen(form()?.as_ref(), "close", move |_| {
        ocr::reset();
        if let Some(a) = input("#ocr-auto") {
            a.set_checked(false);
        }
        if attr(&host, "data-stale") == "true" {
            let _ = win().location().reload();
        }
    })?;
    listen(&doc(), "click", |e| {
        if let Some(t) = target(&e)
            && let Ok(Some(b)) = t.closest("#bank-host button")
            && !b.has_attribute("data-ocr")
            && !BUSY.replace(true)
        {
            run(async move {
                notify("");
                let r = action(b).await;
                BUSY.set(false);
                r
            })
        }
    })?;
    listen(&doc(), "input", |e| {
        if target(&e)
            .is_some_and(|e| matches!(e.id().as_str(), "by-project" | "by-c" | "question-search"))
        {
            refresh(true)
        }
    })?;
    listen(&doc(), "keydown", |e| {
        let Some(k) = e.dyn_ref::<KeyboardEvent>() else {
            return;
        };
        if k.is_composing()
            || target(&e)
                .is_some_and(|t| matches!(t.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT"))
            || find("#question-form[open]").is_some()
        {
            return;
        }
        if k.key() == "/" {
            e.prevent_default();
            if let Some(i) = input("#question-search") {
                let _ = i.focus();
            }
            return;
        }
        let cmd = match k.key().as_str() {
            "ArrowRight" => "next",
            "ArrowLeft" => "prev",
            " " => "reveal",
            _ => return,
        };
        if find(".pager:not([hidden])").is_some()
            && let Some(b) = find(&format!("[data-bank={cmd}]"))
        {
            e.prevent_default();
            run(action(b))
        }
    })
}
