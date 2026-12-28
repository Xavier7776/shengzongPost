use super::*;
use wasm_bindgen_futures::JsFuture;
const EXP: &str = "实验结果对比";
async fn draft(i: &Value) -> Outcome<Value> {
    let mut images = json!({"q":[],"a":[]});
    if i["qCount"] != 0 || i["aCount"] != 0 {
        let url = format!(
            "/api/admin/questions?id={}&revision={}",
            i["id"].as_str().ok_or("无效记录")?,
            i["revision"]
        );
        let r = account::request(&url, "GET", &Value::Null, None).await?;
        if !r.ok() {
            return Err("配图已变更，请刷新".into());
        }
        images = account::data(&r).await?
    }
    let mut out = json!({"images":images});
    for k in ["q", "a", "c", "project", "fav", "archived", "mistakes"] {
        out[k] = i[k].clone()
    }
    Ok(out)
}
pub(super) async fn export() -> Outcome<()> {
    let mut items = vec![];
    for e in elements("[data-item]") {
        items.push(draft(&item(&e)).await?)
    }
    let data = js_sys::Array::new();
    data.push(&JsValue::from_str(
        &json!({"version":2,"items":items}).to_string(),
    ));
    let blob = web_sys::Blob::new_with_str_sequence(&data)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)?;
    let a = doc()
        .create_element("a")?
        .dyn_into::<web_sys::HtmlAnchorElement>()?;
    let now = js_sys::Date::new_0()
        .to_iso_string()
        .as_string()
        .ok_or("日期错误")?;
    a.set_download(&format!(
        "{}-{}.json",
        if experiment() { EXP } else { "题屿题库" },
        &now[..10]
    ));
    a.set_href(&url);
    a.click();
    let cb = Closure::once_into_js(move || {
        let _ = web_sys::Url::revoke_object_url(&url);
    });
    win().set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(), 30000)?;
    Ok(())
}
fn key(n: &Value) -> String {
    json!([n["q"], n["a"], n["c"], n["project"]]).to_string()
}
async fn import(file: File) -> Outcome<()> {
    let raw = JsFuture::from(file.text())
        .await?
        .as_string()
        .ok_or("读取失败")?;
    let data: Value = serde_json::from_str(&raw).map_err(|_| "请选择题屿导出的 JSON 备份。")?;
    if data.get("version").is_some() && data["version"] != 2 && data["version"] != 1 {
        return Err("备份版本不支持".into());
    }
    let items = data["items"].as_array().ok_or("备份格式无效")?;
    let mut drafts = vec![];
    for n in items {
        let row = mindstack::dispatch("question.draft", n).map_err(|_| "记录无效")?;
        if row.is_null() {
            return Err("记录格式或图片大小不符合要求。".into());
        }
        if (row["project"] == EXP) == experiment() {
            drafts.push(row)
        }
    }
    if drafts.is_empty() {
        return Err("未找到当前板块的备份记录。".into());
    }
    if drafts.len() != items.len()
        && !win().confirm_with_message(&format!("只导入当前板块的 {} 条内容？", drafts.len()))?
    {
        return Ok(());
    }
    let mut known: Vec<_> = elements("[data-item]").iter().map(item).collect();
    let mut count = 0;
    for n in drafts.into_iter().rev() {
        let mut duplicate = false;
        let identity = key(&n);
        for old in known.iter().filter(|v| key(v) == identity) {
            let images = if old["images"].is_object() {
                old["images"].clone()
            } else {
                draft(old).await?["images"].take()
            };
            if images == n["images"] {
                duplicate = true;
                break;
            }
        }
        if !duplicate {
            post(
                true,
                json!({"type":"save","revision":0,"id":uuid()?,"item":n}),
            )
            .await?;
            known.push(n);
            count += 1;
            notify(&format!("已导入 {count} 条记录"))
        }
    }
    if count > 0 {
        win().location().reload()?
    } else {
        notify("已跳过重复记录。")
    }
    Ok(())
}
pub(super) fn init() -> Outcome<()> {
    listen(el("#question-import")?.as_ref(), "change", |_| {
        if let Some(file) = input("#question-import")
            .and_then(|i| i.files())
            .and_then(|l| l.get(0))
            && !BUSY.replace(true)
        {
            run(async move {
                let result = import(file).await;
                BUSY.set(false);
                result
            })
        }
    })
}
