use super::*;
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use wasm_bindgen_futures::JsFuture;
const MAX: usize = 409600000;
const FORMAT: &str = "zhiyu-backup-1";
struct Preview {
    raw: String,
    hash: String,
    folders: Value,
}
thread_local! {static PREVIEW:RefCell<Option<Preview>>=const{RefCell::new(None)};static WORKING:Cell<bool>=const{Cell::new(false)};}
fn status(s: &str) {
    caption("#backup-status", s)
}
fn key() -> String {
    format!("study.emptyFolders.{}", owner())
}
fn digest(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}
fn metadata(created: &str, folders: &Value, hash: &str) -> String {
    format!(
        r#"{{"format":"{FORMAT}","created":{},"folders":{folders},"hash":{}}}"#,
        json!(created),
        json!(hash)
    )
}
fn inspect(file: &str) -> Option<(Preview, String)> {
    let (header, rest) = file.split_once('\n')?;
    let raw = rest.strip_suffix('}')?;
    let h: Value =
        serde_json::from_str(&format!("{}}}", header.strip_suffix(",\"data\":")?)).ok()?;
    let hash = h["hash"].as_str()?;
    let created = h["created"].as_str()?;
    let folders = &h["folders"];
    if h["format"] != FORMAT
        || !js_sys::Date::parse(created).is_finite()
        || !folders
            .as_array()?
            .iter()
            .all(|v| v.as_str().is_some_and(|s| s.encode_utf16().count() <= 60))
        || digest(raw) != hash
        || h.get("meta")
            .is_some_and(|m| *m != digest(&metadata(created, folders, hash)))
    {
        return None;
    }
    let data: Value = serde_json::from_str(raw).ok()?;
    let notes = data["study_notes"].as_array()?;
    let trash = notes.iter().filter(|r| !r["deleted_at"].is_null()).count();
    let images =
        data["study_note_images"].as_array()?.len() + data["study_note_inbox"].as_array()?.len();
    let versions = data["study_note_versions"].as_array()?.len();
    let threads = data["study_note_threads"].as_array()?.len();
    let label = format!(
        "{created} · {} 篇笔记 · 回收站 {trash} 篇 · {images} 张原图 · {versions} 个历史版本 · {threads} 个会话",
        notes.len() - trash
    );
    Some((
        Preview {
            raw: raw.to_owned(),
            hash: hash.to_owned(),
            folders: folders.clone(),
        },
        label,
    ))
}
async fn call(b: Value) -> Outcome<Value> {
    collection("recovery", b).await
}
async fn download(prior: bool) -> Outcome<String> {
    status("正在生成备份…");
    let manifest = call(json!({"type":"export"})).await?;
    let transfer = &manifest["transfer"];
    let result = async {
        let mut raw = String::new();
        let parts = manifest["parts"]
            .as_u64()
            .filter(|n| (1..=1024).contains(n))
            .ok_or("备份超过浏览器上限")?;
        for i in 0..parts {
            status(&format!("正在下载 {} / {parts}", i + 1));
            let v = call(json!({"type":"read","transfer":transfer,"index":i})).await?;
            raw.push_str(v["chunk"].as_str().ok_or("无法读取分段")?);
            if raw.len() > MAX {
                return Err("备份超过浏览器上限".into());
            }
        }
        let hash = digest(&raw);
        if manifest["hash"] != hash {
            return Err("传输校验失败，请重新导出。".into());
        }
        let created = js_sys::Date::new_0()
            .to_iso_string()
            .as_string()
            .ok_or("无法读取日期")?;
        let folders = win()
            .local_storage()?
            .and_then(|s| s.get_item(&key()).ok().flatten())
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .filter(Value::is_array)
            .unwrap_or_else(|| json!([]));
        let mut header = metadata(&created, &folders, &hash);
        let meta = digest(&header);
        header.pop();
        header.push_str(&format!(",\"meta\":\"{meta}\",\"data\":\n"));
        let parts = js_sys::Array::new();
        for s in [&header, &raw, "}"] {
            parts.push(&JsValue::from_str(s));
        }
        let blob = web_sys::Blob::new_with_str_sequence(&parts)?;
        let u = web_sys::Url::create_object_url_with_blob(&blob)?;
        let a = doc()
            .create_element("a")?
            .dyn_into::<web_sys::HtmlAnchorElement>()?;
        a.set_href(&u);
        a.set_download(&format!(
            "知屿-{}-{}.json",
            if prior {
                "恢复前备份"
            } else {
                "完整备份"
            },
            created[..19].replace(':', "-")
        ));
        a.click();
        let cb = Closure::once_into_js(move || {
            let _ = web_sys::Url::revoke_object_url(&u);
        });
        win().set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(), 30000)?;
        status("已发起下载，请妥善保管备份文件。");
        Ok(hash)
    }
    .await;
    let _ = call(json!({"type":"release","transfer":transfer})).await;
    result
}
async fn restore(file: Preview) -> Outcome<()> {
    let previous = download(true).await?;
    if !win().confirm_with_message("已发起恢复前备份下载，请先确认文件已保存。确认替换当前空间的全部笔记、回收站、截图和学习记录？")?{return Ok(())}
    let transfer = uuid()?;
    let result:Outcome<()>=async{
let mut rest=file.raw.as_str();let mut parts=0;
while !rest.is_empty(){
let mut units=0;let end=rest.char_indices().find_map(|(i,c)|{units+=c.len_utf16();(units>400000).then_some(i)}).unwrap_or(rest.len());
status(&format!("上传备份 {}%",100-100*rest.len()/file.raw.len()));
call(json!({"type":"write","transfer":transfer,"index":parts,"chunk":&rest[..end]})).await?;
rest=&rest[end..];parts+=1
}
call(json!({"type":"replace","transfer":transfer,"parts":parts,"hash":file.hash,"previous":previous})).await?;
if let Ok(Some(storage))=win().local_storage(){let _=storage.set_item(&key(),&file.folders.to_string());}
go("/notes?overview");Ok(())
}.await;
    if result.is_err() {
        let _ = call(json!({"type":"release","transfer":transfer})).await;
    }
    result
}
pub(super) async fn action(op: &str) -> Outcome<()> {
    if WORKING.replace(true) {
        return Ok(());
    }
    let result: Outcome<()> = async {
        let panel = el("#backup-panel")?.dyn_into::<HtmlDialogElement>()?;
        match op {
            "open" => {
                if DIRTY.get() {
                    save().await?
                }
                panel.show_modal()?
            }
            "close" => panel.close(),
            "export" => {
                if DIRTY.get() {
                    save().await?
                }
                download(false).await?;
            }
            "pick" => {
                let input = input("#backup-file").ok_or("请选择文件")?;
                input.set_value("");
                input.click()
            }
            "inspect" => {
                PREVIEW.set(None);
                show("[data-backup=restore]", false);
                let file = input("#backup-file")
                    .and_then(|i| i.files())
                    .and_then(|f| f.get(0))
                    .ok_or("请选择文件")?;
                if file.size() > MAX as f64 {
                    return Err("此文件超过浏览器恢复上限。".into());
                }
                let s = JsFuture::from(file.text())
                    .await?
                    .as_string()
                    .ok_or("文件读取失败")?;
                let (file, summary) = inspect(&s).ok_or("文件不完整或校验未通过。")?;
                PREVIEW.set(Some(file));
                status(&summary);
                show("[data-backup=restore]", true)
            }
            "restore" => {
                let file = PREVIEW.take().ok_or("请重新选择备份文件")?;
                show("[data-backup=restore]", false);
                restore(file).await?
            }
            _ => {}
        }
        Ok(())
    }
    .await;
    WORKING.set(false);
    if let Err(e) = result {
        status(
            &e.as_string()
                .unwrap_or_else(|| "备份操作失败，请重试。".into()),
        )
    }
    Ok(())
}
pub(super) fn init() -> Outcome<()> {
    listen(el("#backup-file")?.as_ref(), "change", |_| {
        run(action("inspect"))
    })?;
    listen(el("#backup-panel")?.as_ref(), "cancel", |e| {
        if WORKING.get() {
            e.prevent_default()
        }
    })
}
