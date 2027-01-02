use super::*;
use maud::html;
use serde::{Deserialize, Serialize};
const CLOCK: &str = "mindstack.focus.v1";
#[derive(Clone, Copy, Serialize, Deserialize)]
struct Timer {
    minutes: u32,
    seconds: u32,
    end: u64,
}
impl Timer {
    fn new(minutes: u32) -> Self {
        Self {
            minutes,
            seconds: minutes * 60,
            end: 0,
        }
    }
    fn left(self) -> u32 {
        if self.end == 0 {
            self.seconds
        } else {
            self.end.saturating_sub(now()).div_ceil(1000) as u32
        }
    }
    fn toggle(self) -> Self {
        let seconds = self.left();
        if self.end > 0 && seconds > 0 {
            Self {
                seconds,
                end: 0,
                ..self
            }
        } else {
            let seconds = if seconds == 0 {
                self.minutes * 60
            } else {
                seconds
            };
            Self {
                seconds,
                end: now() + seconds as u64 * 1000,
                ..self
            }
        }
    }
}
fn now() -> u64 {
    js_sys::Date::now() as u64
}
thread_local! {
    static TIMER: Cell<Timer> = Cell::new(Timer::new(30));
    static INTERVAL: Cell<Option<i32>> = const { Cell::new(None) };
    static CLOCK_TICK: Closure<dyn FnMut()> = Closure::new(|| {
        refresh();
        sync_interval();
    });
}
fn sync_interval() {
    let clock = TIMER.get();
    let active = clock.end > 0 && clock.left() > 0;
    match (active, INTERVAL.get()) {
        (true, None) => CLOCK_TICK.with(|cb| {
            if let Ok(id) = win().set_interval_with_callback_and_timeout_and_arguments_0(
                cb.as_ref().unchecked_ref(),
                500,
            ) {
                INTERVAL.set(Some(id));
            }
        }),
        (false, Some(id)) => {
            win().clear_interval_with_handle(id);
            INTERVAL.set(None);
        }
        _ => {}
    }
}
fn read<T: serde::de::DeserializeOwned>(key: &str) -> Option<T> {
    let s = win().local_storage().ok()??.get_item(key).ok()??;
    serde_json::from_str(&s).ok()
}
fn refresh() {
    let clock = TIMER.get();
    let left = clock.left();
    let running = clock.end > 0 && left > 0;
    let full = clock.minutes * 60;
    let time = format!("{:02}:{:02}", left / 60, left % 60);
    caption("#clock-text", &time);
    caption("#clock-full", &time);
    caption(
        "#clock-status",
        if running {
            "专注中"
        } else if left == 0 {
            "专注完成"
        } else if left == full {
            "准备专注"
        } else {
            "已暂停"
        },
    );
    caption(
        "#clock-toggle",
        if running {
            "暂停"
        } else if left == 0 {
            "再来一轮"
        } else if left == full {
            "开始专注"
        } else {
            "继续专注"
        },
    );
    if let Some(sel) = find("#clock-duration").and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
    {
        sel.set_disabled(running || left > 0 && left < full);
        sel.set_value(&clock.minutes.to_string());
    }
}
fn restore() {
    if let Some(t) = read::<Timer>(CLOCK)
        && [15, 25, 30, 45, 60].contains(&t.minutes)
        && t.seconds <= t.minutes * 60
        && t.end <= now() + t.minutes as u64 * 60000
    {
        TIMER.set(t)
    }
    refresh();
    sync_interval();
}
fn update(t: Timer) {
    TIMER.set(t);
    refresh();
    sync_interval();
    if let Ok(Some(s)) = win().local_storage() {
        let _ = s.set_item(CLOCK, &json!(t).to_string());
    }
}
fn folder_key() -> String {
    format!("study.emptyFolders.{}", owner())
}
fn empty_folders() -> Vec<String> {
    read::<Vec<String>>(&folder_key())
        .unwrap_or_default()
        .into_iter()
        .filter(|f| !f.is_empty() && f.encode_utf16().count() <= 60)
        .take(500)
        .collect()
}
pub(super) fn init() -> Outcome<()> {
    for folder in empty_folders() {
        if elements("[data-directory]")
            .iter()
            .any(|e| attr(e, "data-directory") == folder)
        {
            continue;
        }
        let path = format!(
            "/notes?list&folder={}",
            js_sys::encode_uri_component(&folder)
                .as_string()
                .unwrap_or_default()
        );
        el("#local-folders")?.insert_adjacent_html(
            "beforeend",
            &html! {a href=(path) data-directory=(folder){span{(folder)}}}.into_string(),
        )?;
        for sel in ["#folders", "#format-folder"] {
            if let Some(dest) = find(sel) {
                dest.insert_adjacent_html(
                    "beforeend",
                    &html! {option value=(folder){(folder)}}.into_string(),
                )?
            }
        }
    }
    listen(el("#format-source")?.as_ref(), "input", |_| {
        let _ = raw();
    })?;
    if find("#open-clock").is_none() {
        return Ok(());
    }
    restore();
    for key in ["pageshow", "storage"] {
        listen(&win(), key, |_| restore())?
    }
    listen(el("#clock-duration")?.as_ref(), "change", |_| {
        if let Ok(n) = value("#clock-duration").parse()
            && [15, 25, 30, 45, 60].contains(&n)
        {
            update(Timer::new(n))
        }
    })?;
    sync_interval();
    Ok(())
}
pub(super) fn click(b: &Element) -> Outcome<bool> {
    match b.id().as_str() {
        "defense-folders" => {
            let expanded = attr(b, "aria-expanded") != "true";
            set(b, "aria-expanded", expanded);
            for entry in elements(".index .child") {
                visible(&entry, expanded)
            }
        }
        "new-folder" => {
            if let Some(name) = win().prompt_with_message("新建目录")? {
                let folder = name.trim();
                if folder.is_empty() || folder.encode_utf16().count() > 60 {
                    return Err("目录名称应为 1 至 60 个字".into());
                }
                if DIRTY.get() || BUSY.get() {
                    return Err("请先保存当前笔记".into());
                }
                let mut folders = empty_folders();
                if !elements("[data-directory]")
                    .iter()
                    .any(|e| attr(e, "data-directory") == folder)
                {
                    folders.insert(0, folder.to_string());
                    win()
                        .local_storage()?
                        .ok_or("无法保存空目录")?
                        .set_item(&folder_key(), &json!(folders).to_string())?;
                }
                go(&format!(
                    "/notes?list&folder={}",
                    js_sys::encode_uri_component(folder)
                        .as_string()
                        .unwrap_or_default()
                ))
            }
        }
        "open-clock" => el("#timer-window")?
            .dyn_into::<HtmlDialogElement>()?
            .show_modal()?,
        "close-clock" => el("#timer-window")?
            .dyn_into::<HtmlDialogElement>()?
            .close(),
        "clock-toggle" => update(TIMER.get().toggle()),
        "clock-reset" => update(Timer::new(TIMER.get().minutes)),
        _ => return Ok(false),
    }
    Ok(true)
}
fn raw() -> Outcome<()> {
    show("#format-preview", false);
    show("#format-source", true);
    caption(
        "#format-status",
        &format!(
            "{} / 16,000 字",
            value("#format-source").encode_utf16().count()
        ),
    );
    caption("#format-commit", "预览排版");
    Ok(())
}
pub(super) async fn format(op: &str) -> Outcome<()> {
    let modal = el("#format-dialog")?.dyn_into::<HtmlDialogElement>()?;
    if op == "open" {
        raw()?;
        modal.show_modal()?;
        el("#format-source")?.dyn_into::<HtmlElement>()?.focus()?;
        return Ok(());
    }
    if op == "close" {
        modal.close();
        return Ok(());
    }
    if op == "raw" {
        return raw();
    }
    let src = value("#format-source");
    let lines = src
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>();
    if lines.is_empty() {
        return Err("请先粘贴文字".into());
    }
    let preview = el("#format-preview")?;
    let append = value("#format-method") == "append";
    if op == "commit" && !preview.has_attribute("hidden") {
        if BUSY.get() {
            return Err("正在保存，请稍候。".into());
        }
        if append {
            let editor = el("#note-editor")?;
            editor.insert_adjacent_html("beforeend", &preview.inner_html())?;
            set(&editor, "data-edited", true);
            changed();
            modal.close();
            assign("#format-source", "");
            save().await?;
        } else {
            if DIRTY.get() {
                save().await?
            }
            let id = uuid()?;
            let folder = value("#format-folder");
            let body = serialize(&preview, &[], 0)?.remove(0);
            let data = json!({"type":"save","id":id,"revision":0,"draft":{"title":attr(&preview,"data-title"),"folder":if folder.is_empty(){attr(&preview,"data-folder")}else{folder},"body":body,"quiz":[]}});
            let commit = el("#format-commit")?;
            set(&commit, "disabled", true);
            let result = post(false, data).await;
            commit.remove_attribute("disabled")?;
            result?;
            modal.close();
            go(&format!("/notes?id={id}"))
        }
        return Ok(());
    }
    let plan = if op == "ai" {
        caption("#format-status", "正在排版…");
        let v = collection("format", json!({"text":src})).await?;
        if value("#format-source") != src || !modal.open() {
            return Ok(());
        }
        v
    } else {
        Value::Null
    };
    let title = plan["title"]
        .as_str()
        .unwrap_or(lines[0])
        .chars()
        .take(80)
        .collect::<String>();
    set(&preview, "data-title", title);
    set(
        &preview,
        "data-folder",
        plan["folder"].as_str().unwrap_or("待定"),
    );
    preview.set_inner_html(&html!{
 @for (i,line) in lines.iter().enumerate(){
 @let kind=plan["kinds"][i].as_str().unwrap_or_else(||if line.ends_with(['？','?'])||line.starts_with("问："){"question"}else if line.starts_with("答："){"answer"}else if line.starts_with('#'){"heading"}else if line.starts_with("- "){"bullet"}else{"text"});
 @match kind{"heading"|"title"|"question"=>{h3{(line)}},"answer"=>{blockquote{p{(line)}}},"bullet"=>{ul{li{(line)}}},"code"=>{pre{(line)}},_=>{p{(line)}}}
 }
 }.into_string());
    show("#format-source", false);
    show("#format-preview", true);
    caption(
        "#format-commit",
        if append {
            "追加到笔记"
        } else {
            "保存为笔记"
        },
    );
    caption(
        "#format-status",
        &format!(
            "{} · {} 个段落",
            if op == "ai" {
                "AI 排版"
            } else {
                "本地排版"
            },
            lines.len()
        ),
    );
    Ok(())
}
