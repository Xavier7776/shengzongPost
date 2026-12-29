use super::*;
use wasm_bindgen_futures::spawn_local;
use web_sys::{
    ClipboardEvent, DragEvent, File, FileReader, HtmlSelectElement, HtmlTextAreaElement,
};
mod bank;
mod notes;
type Outcome<T> = Result<T, JsValue>;
fn el(s: &str) -> Outcome<Element> {
    find(s).ok_or_else(|| JsValue::from_str("页面已更新，请刷新"))
}
fn attr(e: &Element, k: &str) -> String {
    e.get_attribute(k).unwrap_or_default()
}
fn set(e: &Element, k: &str, v: impl ToString) {
    let _ = e.set_attribute(k, &v.to_string());
}
fn visible(e: &Element, v: bool) {
    let _ = e.toggle_attribute_with_force("hidden", !v);
}
fn value(s: &str) -> String {
    let Some(e) = find(s) else {
        return String::new();
    };
    if let Some(a) = e.dyn_ref::<HtmlTextAreaElement>() {
        a.value()
    } else if let Some(a) = e.dyn_ref::<HtmlSelectElement>() {
        a.value()
    } else {
        input(s).map(|a| a.value()).unwrap_or_default()
    }
}
fn assign(s: &str, v: &str) {
    if let Some(e) = input(s) {
        e.set_value(v)
    } else if let Some(a) = find(s).and_then(|e| e.dyn_into::<HtmlTextAreaElement>().ok()) {
        a.set_value(v)
    }
}
fn owner() -> i32 {
    find("#notes-host,#bank-host")
        .and_then(|e| attr(&e, "data-owner").parse().ok())
        .unwrap_or(0)
}
fn notify(msg: &str) {
    for s in ["#notice", "#q-error"] {
        caption(s, msg);
        show(s, !msg.is_empty())
    }
}
fn run(f: impl Future<Output = Outcome<()>> + 'static) {
    spawn_local(async move {
        if let Err(err) = f.await {
            notify(
                &err.as_string()
                    .unwrap_or_else(|| "操作失败，请重试。".into()),
            )
        }
    })
}
fn uuid() -> Outcome<String> {
    Ok(win().crypto()?.random_uuid())
}
async fn post(bank: bool, mut body: Value) -> Outcome<Value> {
    body["owner"] = json!(owner());
    let url = if bank {
        "/api/admin/questions"
    } else {
        "/api/admin/notes"
    };
    let r = account::request(url, "POST", &body, None).await?;
    let data = account::data(&r).await?;
    if !r.ok() {
        return Err(data["error"]
            .as_str()
            .unwrap_or("无法保存，请重试。")
            .into());
    }
    Ok(data)
}
fn upload(files: web_sys::FileList, side: String) -> Outcome<()> {
    if find("#bank-host").is_some() {
        let images = (0..files.length())
            .filter_map(|n| files.get(n))
            .collect::<Vec<_>>();
        return bank::ocr::add(images, side);
    }
    let Some(file) = files.get(0) else {
        return Ok(());
    };
    if file.size() > 2_699_960.
        || !matches!(
            file.type_().as_str(),
            "image/jpeg" | "image/png" | "image/webp"
        )
    {
        notify("请选择 2.7 MB 以内的 PNG、JPEG 或 WebP 图片。");
        return Ok(());
    }
    let reader = FileReader::new()?;
    let r = reader.clone();
    let cb = Closure::once_into_js(move || {
        if let Some(url) = r.result().ok().and_then(|v| v.as_string()) {
            run(notes::attach(url))
        }
    });
    reader.set_onload(Some(cb.unchecked_ref()));
    reader.read_as_data_url(&file)
}
fn side(e: &Event) -> String {
    target(e)
        .and_then(|x| x.closest("[data-side]").ok().flatten())
        .and_then(|x| x.get_attribute("data-side"))
        .or_else(|| doc().active_element().map(|el| el.id()))
        .unwrap_or_default()
}
pub fn init() -> Outcome<()> {
    if find("#new-visitor").is_some() {
        spawn_local(async {
            let r = account::request("/api/admin/notes/session", "POST", &json!({}), None).await;
            if r.is_ok_and(|v| v.ok())
                && !win()
                    .location()
                    .search()
                    .unwrap_or_default()
                    .ends_with("visitor=1")
            {
                let mut query = win().location().search().unwrap_or_default();
                query.push(if query.is_empty() { '?' } else { '&' });
                let _ = win().location().replace(&format!("/notes{query}visitor=1"));
            } else {
                caption(
                    "#new-visitor",
                    "无法创建笔记空间，请允许本站使用 Cookie 后重试。",
                )
            }
        });
        return Ok(());
    }
    let notes = find("#notes-host").is_some();
    if !notes && find("#bank-host").is_none() {
        return Ok(());
    }
    if notes {
        notes::init()?
    } else {
        bank::init()?
    }
    listen(&doc(), "change", |e| {
        let Some(el) = target(&e) else { return };
        let Some(i) = el.dyn_ref::<HtmlInputElement>().filter(|i| {
            i.type_() == "file" && !matches!(i.id().as_str(), "backup-file" | "question-import")
        }) else {
            return;
        };
        if let Some(f) = i.files().filter(|l| l.length() > 0) {
            let _ = upload(f, attr(&el, "data-upload"));
            i.set_value("")
        }
    })?;
    listen(&doc(), "paste", move |e| {
        let Some(data) = e
            .dyn_ref::<ClipboardEvent>()
            .and_then(|e| e.clipboard_data())
        else {
            return;
        };
        if let Some(file) = data.files().filter(|l| l.length() > 0) {
            e.prevent_default();
            let _ = upload(file, side(&e));
        } else if notes
            && target(&e).is_some_and(|x| x.closest("#note-editor").ok().flatten().is_some())
        {
            e.prevent_default();
            if let Some(html) = crate::clipboard::content(&data, false) {
                let _ = doc()
                    .unchecked_into::<web_sys::HtmlDocument>()
                    .exec_command_with_show_ui_and_value("insertHTML", false, &html);
            } else {
                notes::text(&data.get_data("text/plain").unwrap_or_default());
            }
        }
    })?;
    listen(&doc(), "dragover", |e| e.prevent_default())?;
    listen(&doc(), "drop", |e| {
        e.prevent_default();
        if let Some(f) = e
            .dyn_ref::<DragEvent>()
            .and_then(|d| d.data_transfer())
            .and_then(|d| d.files())
            .filter(|l| l.length() > 0)
        {
            let _ = upload(f, side(&e));
        }
    })
}
