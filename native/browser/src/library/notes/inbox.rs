use super::learn::{data, f, list};
use super::*;
use maud::html;
pub(super) async fn stage(image: String) -> Outcome<()> {
    let result = collection(
        "inbox",
        json!({"type":"stage","imageId":uuid()?,"image":image}),
    )
    .await?;
    if result.get("duplicate").is_some() {
        return Err("该截图已保存在笔记中。".into());
    }
    open().await
}
pub(super) async fn open() -> Outcome<()> {
    let panel = el("#inbox")?;
    visible(&panel, true);
    set(&el("[data-inbox=toggle]")?, "aria-expanded", true);
    let r = account::request(
        "/api/admin/notes/inbox",
        "GET",
        &Value::Null,
        Some(&owner().to_string()),
    )
    .await?;
    if !r.ok() {
        return Err("无法加载待处理截图。".into());
    }
    let items = account::data(&r).await?;
    panel.set_inner_html(&html!{
p.hint{"上传或粘贴截图到待处理列表，关闭列表后直接添加到笔记。"}
@for item in list(&items){
@let plan=&item["plan"];
div.study-card data-capture=(item){
img alt="待处理截图" src=(format!("/api/admin/notes/inbox?imageId={}",f(item,"id"))) loading="lazy";
@if !plan.is_null(){strong{(f(&plan["analysis"],"title"))}p{(f(&plan["analysis"],"summary"))}p{(f(plan,"reason"))}
@if plan["action"]=="merge"||plan["action"]=="new"{button.primary data-inbox="apply"{(if plan["action"]=="merge"{"合并到关联笔记"}else{"新建并整理"})}}
button data-inbox="manual"{"另存为新笔记"}
}
div.study-row{button data-inbox="analyze"{"AI 分析"}button data-inbox="keep"{"仅保留原图"}button data-inbox="discard"{"丢弃"}}
}
}
}.into_string());
    Ok(())
}
pub(super) async fn action(b: &Element) -> Outcome<()> {
    let op = attr(b, "data-inbox");
    if op == "toggle" {
        if find("#inbox[hidden]").is_some() {
            return open().await;
        }
        show("#inbox", false);
        set(b, "aria-expanded", false);
        return Ok(());
    }
    let item = data(
        &b.closest("[data-capture]")?.ok_or("截图已变化")?,
        "data-capture",
    );
    let plan = &item["plan"];
    let img = &item["id"];
    let host = el("#notes-host")?;
    if DIRTY.get() {
        save().await?
    }
    let current = if id(&host).is_empty() {
        None
    } else {
        Some(id(&host))
    };
    match op.as_str() {
        "analyze" => {
            set(b, "disabled", "");
            let res=collection("analyze",json!({"id":current,"style":value("#ai-style"),"imageId":img,"inbox":true,"last":null})).await;
            b.remove_attribute("disabled")?;
            res?;
        }
        "discard" => {
            if !win().confirm_with_message("丢弃这张待处理截图？")? {
                return Ok(());
            }
            collection("inbox", json!({"type":"discard","imageId":img})).await?;
        }
        "manual" | "apply" | "keep" => {
            let target = match op.as_str() {
                "manual" => Value::Null,
                "keep" => json!(current),
                _ => plan["target"].clone(),
            };
            let result=collection("inbox",json!({"type":if op=="keep"{"keep"}else{"apply"},"target":target,"imageId":img,"manual":op=="manual","folder":value("#folder"),"revision":revision(&host)})).await?;
            go(&format!("/notes?id={}", f(&result["entry"], "id")));
            return Ok(());
        }
        _ => {}
    }
    open().await
}
