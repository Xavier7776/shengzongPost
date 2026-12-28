use super::*;
use maud::html;
fn plain(v: &Value, out: &mut String) {
    if let Some(t) = v["text"].as_str() {
        out.push_str(t)
    }
    for c in v["content"].as_array().into_iter().flatten() {
        plain(c, out)
    }
    if matches!(
        v["type"].as_str(),
        Some("paragraph" | "heading" | "codeBlock" | "hardBreak")
    ) {
        out.push('\n')
    }
}
fn render(data: &Value) -> String {
    let versions = data["versions"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let removed = data["removed"].as_u64().unwrap_or_default();
    html!{
 p.hint{(if versions.is_empty(){"暂无历史版本。编辑并保存笔记后，旧内容会保留在这里。"}else{"最多保留最近 30 个版本。恢复时会先保存当前内容，并保留后来添加的截图。"})}
 @if removed>0{button.primary data-version="images"{"仅找回已移除的 "(removed)" 张原图"}}
 @for v in versions{
 @let mut body=String::new();
 @let _=plain(&v["body"],&mut body);
 @let date=js_sys::Date::new(&v["created"].as_str().unwrap_or_default().into()).to_locale_string("zh-CN",&JsValue::UNDEFINED).as_string().unwrap_or_default();
 details{
 summary{"版本 "(v["revision"])" · "(date)" · "(v["title"].as_str().unwrap_or_default())}
 small{(v["folder"].as_str().filter(|s|!s.is_empty()).unwrap_or("未分类"))"　"
 @for t in v["tags"].as_array().into_iter().flatten().filter_map(Value::as_str){"#"(t)" "}
 "　"(v["quiz"].as_array().map_or(0,Vec::len))" 道自测题"
 @if let Some(images)=v["images"].as_array(){" · "(images.len())" 张原图"}}
 p{(if body.trim().is_empty(){"（空白正文）"}else{&body})}
 @for q in v["quiz"].as_array().into_iter().flatten(){p{(q["question"].as_str().unwrap_or_default())"\n"(q["answer"].as_str().unwrap_or_default())}}
 button.primary data-version=(v["revision"]){"恢复此版本"}
 }
 }
 }.into_string()
}
pub(super) async fn action(button: &Element, host: &Element) -> Outcome<()> {
    let dialog = el("#note-versions")?.dyn_into::<HtmlDialogElement>()?;
    if button.id() == "versions-close" {
        dialog.close();
        return Ok(());
    }
    if button.id() == "versions" {
        save().await?;
        let rev = revision(host);
        let url = format!(
            "/api/admin/notes/inbox?history={}&includeRemoved=1",
            id(host)
        );
        let r = account::request(&url, "GET", &Value::Null, Some(&owner().to_string())).await?;
        if !r.ok() {
            return Err("读取历史版本失败，请稍后重试。".into());
        }
        let data = account::data(&r).await?;
        if DIRTY.get() || BUSY.get() || rev != revision(host) {
            return Err("笔记已更改，请重新打开历史版本。".into());
        }
        el("#versions-list")?.set_inner_html(&render(&data));
        set(&dialog, "data-revision", rev);
        return dialog.show_modal();
    }
    let version = attr(button, "data-version");
    let images = version == "images";
    if !images
        && !win().confirm_with_message(
            "恢复此版本？将恢复标题、目录、标签、正文、自测题和该版本的原图。当前内容会自动备份。",
        )?
    {
        return Ok(());
    }
    if BUSY.get() || DIRTY.get() || revision(&dialog) != revision(host) {
        return Err("笔记已更改，请重新打开历史版本。".into());
    }
    let command = json!({"type":if images{"restoreImages"}else{"restore"},"target":id(host),"revision":revision(host),"version":version.parse::<u32>().ok()});
    BUSY.set(true);
    let result = collection("inbox", command).await;
    BUSY.set(false);
    dialog.close();
    result?;
    win().location().reload()
}
