//! Rust owns image preparation, cancellation, draft consistency and text review.
//! Tesseract's prebuilt worker and language models are served by this site.
use super::*;
use js_sys::{Array, Function, Promise, Reflect};
use wasm_bindgen_futures::JsFuture;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, HtmlImageElement, ImageBitmap};
#[derive(Default)]
struct Batch {
    images: Vec<(String, String)>,
    raw: Value,
    pretty: Value,
    original: bool,
}
thread_local! {
 static CURRENT:RefCell<Batch>=RefCell::default();
 static EPOCH:Cell<u32>=const{Cell::new(0)};
 static WORKER:RefCell<Option<JsValue>>=const{RefCell::new(None)};
 static UPLOADING:Cell<bool>=const{Cell::new(false)};
 static DEADLINE:Cell<i32>=const{Cell::new(0)};
 static TIMEOUT:Closure<dyn FnMut()>=Closure::new(||{cancel();caption("#ocr-info","识别超时，可重试或直接使用配图。")});
}
fn prop(v: &JsValue, k: &str) -> Outcome<JsValue> {
    Reflect::get(v, &k.into())
}
fn invoke(v: &JsValue, k: &str, args: &Array) -> Outcome<JsValue> {
    prop(v, k)?.dyn_into::<Function>()?.apply(v, args)
}
async fn call(v: &JsValue, k: &str, args: Array) -> Outcome<JsValue> {
    JsFuture::from(Promise::resolve(&invoke(v, k, &args)?)).await
}
fn terminate(worker: JsValue) {
    let _ = invoke(&worker, "terminate", &Array::new());
}
fn stop() {
    win().clear_timeout_with_handle(DEADLINE.get());
    if let Some(w) = WORKER.take() {
        terminate(w);
    }
}
fn cancel() {
    EPOCH.set(EPOCH.get().wrapping_add(1));
    stop();
}
pub(super) fn reset() {
    cancel();
    CURRENT.replace(Batch::default());
    show("#ocr-panel", false);
    show("#ocr-preview", false);
    caption("#ocr-info", "图片识别");
    caption("#ocr-result", "");
    if let Some(b) = input("#ocr-remove") {
        b.set_checked(false)
    }
}
fn all() -> Vec<(String, String)> {
    DRAFT.with_borrow(|v| {
        let mut out = vec![];
        for side in ["q", "a"] {
            for url in v["images"][side]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                out.push((side.into(), url.into()))
            }
        }
        out
    })
}
pub(super) fn available() {
    show("#ocr-panel", !all().is_empty())
}
fn canvas(w: u32, h: u32, ocr: bool) -> Outcome<(HtmlCanvasElement, CanvasRenderingContext2d)> {
    let c = doc()
        .create_element("canvas")?
        .dyn_into::<HtmlCanvasElement>()?;
    let scale = if ocr {
        (2200. / w.max(h) as f64).min(2.)
    } else {
        (2000. / w.max(h) as f64).min(1.)
    };
    c.set_width((w as f64 * scale).round().max(1.) as u32);
    c.set_height((h as f64 * scale).round().max(1.) as u32);
    let ctx = c
        .get_context("2d")?
        .ok_or("浏览器无法处理图片")?
        .dyn_into::<CanvasRenderingContext2d>()?;
    Ok((c, ctx))
}
async fn prepare(f: File) -> Outcome<String> {
    if f.size() > 15. * 1024. * 1024.
        || !matches!(
            f.type_().as_str(),
            "image/png" | "image/jpeg" | "image/webp"
        )
    {
        return Err("请选择 15 MB 以内的 PNG、JPEG 或 WebP 图片。".into());
    }
    let bitmap = JsFuture::from(win().create_image_bitmap_with_blob(&f)?)
        .await?
        .dyn_into::<ImageBitmap>()?;
    let (c, ctx) = canvas(bitmap.width(), bitmap.height(), false)?;
    let drawn = ctx.draw_image_with_image_bitmap_and_dw_and_dh(
        &bitmap,
        0.,
        0.,
        c.width().into(),
        c.height().into(),
    );
    bitmap.close();
    drawn?;
    c.to_data_url_with_type_and_encoder_options("image/webp", &0.88.into())
}
fn enabled(val: bool) {
    for b in elements("[data-bank=save],[data-bank=again],[data-upload]") {
        let _ = b.toggle_attribute_with_force("disabled", !val);
    }
}
pub(in crate::library) fn add(files: Vec<File>, side: String) -> Outcome<()> {
    if UPLOADING.replace(true) {
        notify("图片处理中，请稍后再添加。");
        return Ok(());
    }
    run(async move {
        enabled(false);
        let r = append(files, side).await;
        enabled(true);
        UPLOADING.set(false);
        r
    });
    Ok(())
}
async fn append(files: Vec<File>, side: String) -> Outcome<()> {
    if !form()?.open() {
        edit(None).await?
    }
    let side = if side == "a" { "a" } else { "q" };
    let existing = all();
    if files.len() + existing.len() > 8 {
        return Err("每道题最多插入 8 张图片。".into());
    }
    let mut size = existing.iter().map(|(_, s)| s.len()).sum::<usize>();
    let mut batch = vec![];
    let ticket = EPOCH.get();
    for file in files {
        let url = prepare(file).await?;
        if ticket != EPOCH.get() || !form()?.open() {
            return Ok(());
        }
        size += url.len();
        if size > 3600000 {
            return Err("图片总量超过限制，请减少图片或裁剪后重试。".into());
        }
        batch.push((side.to_owned(), url));
    }
    DRAFT.with_borrow_mut(|v| {
        if let Some(images) = v["images"][side].as_array_mut() {
            images.extend(batch.iter().map(|(_, url)| json!(url)))
        }
    });
    thumbs()?;
    start(batch);
    Ok(())
}
fn start(images: Vec<(String, String)>) {
    reset();
    if images.is_empty() {
        return;
    }
    show("#ocr-panel", true);
    caption("#ocr-info", "正在准备文字识别…");
    CURRENT.with_borrow_mut(|b| b.images = images.clone());
    let ticket = EPOCH.get();
    TIMEOUT.with(|f| {
        DEADLINE.set(
            win()
                .set_timeout_with_callback_and_timeout_and_arguments_0(
                    f.as_ref().unchecked_ref(),
                    90000,
                )
                .unwrap_or_default(),
        )
    });
    spawn_local(async move {
        let v = recognize(ticket, images).await;
        if EPOCH.get() != ticket {
            return;
        }
        stop();
        match v {
            Ok(text) if text["q"] != "" || text["a"] != "" => {
                CURRENT.with_borrow_mut(|b| b.raw = text);
                display();
                if auto() {
                    format_text().await
                }
            }
            Ok(_) => caption(
                "#ocr-info",
                "没有识别到文字，可保留配图或换一张清晰的截图。",
            ),
            Err(_) => caption("#ocr-info", "文字识别失败，可重试或直接使用配图。"),
        }
    })
}
fn compact(s: &str) -> String {
    let han = |c: char| matches!(c,'\u{3400}'..='\u{9fff}'|'\u{20000}'..='\u{2fa1f}');
    let mut out = String::new();
    let mut spaces = 0;
    for c in s.trim().chars() {
        if c == ' ' {
            spaces += 1;
            continue;
        }
        if spaces > 0 && !(han(c) && out.chars().next_back().is_some_and(han)) {
            out.push_str(&" ".repeat(spaces))
        }
        spaces = 0;
        out.push(c)
    }
    out
}
async fn recognize(ticket: u32, images: Vec<(String, String)>) -> Outcome<Value> {
    let engine = prop(&win(), "Tesseract")?;
    let path = format!("{}/question-ocr", win().location().origin()?);
    let config=js_sys::JSON::parse(&json!({"workerPath":format!("{path}/worker.min.js"),"corePath":path,"langPath":path,"workerBlobURL":false}).to_string())?;
    let handler = Closure::<dyn FnMut(JsValue)>::new(|_| {});
    Reflect::set(&config, &"errorHandler".into(), handler.as_ref())?;
    let worker = call(
        &engine,
        "createWorker",
        Array::of3(&"chi_sim+eng".into(), &1.into(), &config),
    )
    .await?;
    if ticket != EPOCH.get() {
        terminate(worker);
        return Err("已取消".into());
    }
    WORKER.replace(Some(worker.clone()));
    let opts = js_sys::JSON::parse(r#"{"tessedit_pageseg_mode":"6"}"#)?;
    call(&worker, "setParameters", Array::of1(&opts)).await?;
    let mut text = json!({"q":"","a":""});
    for (i, (side, src)) in images.iter().enumerate() {
        if ticket != EPOCH.get() {
            return Err("已取消".into());
        }
        caption(
            "#ocr-info",
            &format!("正在识别图片 {} / {}", i + 1, images.len()),
        );
        let image = HtmlImageElement::new()?;
        image.set_src(src);
        JsFuture::from(image.decode()).await?;
        let (c, ctx) = canvas(image.natural_width(), image.natural_height(), true)?;
        ctx.set_fill_style_str("white");
        ctx.fill_rect(0., 0., c.width().into(), c.height().into());
        ctx.draw_image_with_html_image_element_and_dw_and_dh(
            &image,
            0.,
            0.,
            c.width().into(),
            c.height().into(),
        )?;
        let result = call(&worker, "recognize", Array::of1(&c)).await?;
        let s = compact(
            &prop(&prop(&result, "data")?, "text")?
                .as_string()
                .unwrap_or_default(),
        );
        let old = text[side].as_str().unwrap_or_default();
        text[side] = json!(format!("{old}\n{s}").trim());
    }
    Ok(text)
}
fn auto() -> bool {
    input("#ocr-auto").is_some_and(|i| i.checked())
}
fn selected(b: &Batch) -> &Value {
    if auto() && !b.original && !b.pretty.is_null() {
        &b.pretty
    } else {
        &b.raw
    }
}
fn display() {
    CURRENT.with_borrow(|b| {
        if b.raw.is_null() {
            return;
        }
        let v = selected(b);
        let pretty = auto() && !b.pretty.is_null();
        let active = pretty && !b.original;
        caption(
            "#ocr-info",
            if active {
                "排版预览"
            } else {
                "图片识别"
            },
        );
        caption(
            "#ocr-result",
            &format!(
                "题目\n{}\n答案\n{}",
                v["q"].as_str().unwrap_or_default(),
                v["a"].as_str().unwrap_or_default()
            ),
        );
        show("#ocr-preview", true);
        show("[data-ocr=original]", pretty);
        caption(
            "[data-ocr=original]",
            if active {
                "对照原文"
            } else {
                "查看排版"
            },
        );
        caption(
            "[data-ocr=accept]",
            if active {
                "采用排版"
            } else {
                "填入原文"
            },
        );
    })
}
async fn format_text() {
    let raw = CURRENT.with_borrow(|b| b.raw.clone());
    if raw.is_null() || !auto() {
        return;
    }
    let ticket = EPOCH.get();
    caption("#ocr-info", "AI 排版中…");
    let res = async {
        let r = account::request("/api/admin/questions/format", "POST", &raw, None)
            .await
            .ok()?;
        if !r.ok() {
            return None;
        }
        account::data(&r).await.ok()
    }
    .await;
    if ticket != EPOCH.get() || !auto() {
        return;
    }
    if let Some(v) = res {
        CURRENT.with_borrow_mut(|b| b.pretty = v);
        display()
    } else {
        caption("#ocr-info", "排版失败，可使用原文。")
    }
}
fn accept() -> Outcome<()> {
    let remove = input("#ocr-remove").is_some_and(|b| b.checked());
    CURRENT.with_borrow(|b| -> Outcome<()> {
        let v = selected(b);
        let mut next = vec![];
        for (side, limit) in [("q", 8000), ("a", 32000)] {
            let id = format!("#{side}");
            let mut s = value(&id);
            let extra = v[side].as_str().unwrap_or_default();
            if !extra.is_empty() {
                if !s.is_empty() {
                    s.push('\n')
                }
                s.push_str(extra)
            }
            if s.encode_utf16().count() > limit {
                return Err("识别后文字过长，请精简现有内容。".into());
            }
            next.push((id, s));
        }
        for (id, text) in next {
            assign(&id, &text)
        }
        if remove {
            DRAFT.with_borrow_mut(|d| {
                for (side, url) in &b.images {
                    if let Some(a) = d["images"][side].as_array_mut()
                        && let Some(i) = a.iter().rposition(|s| s == url)
                    {
                        a.remove(i);
                    }
                }
            });
        }
        Ok(())
    })?;
    reset();
    available();
    thumbs()
}
pub(super) fn init() -> Outcome<()> {
    listen(el("#ocr-auto")?.as_ref(), "change", |_| {
        CURRENT.with_borrow_mut(|b| b.original = false);
        display();
        if auto() {
            spawn_local(format_text())
        }
    })?;
    listen(el("#ocr-panel")?.as_ref(), "click", |e| {
        match target(&e)
            .and_then(|b| b.get_attribute("data-ocr"))
            .as_deref()
        {
            Some("retry") => start(all()),
            Some("original") => {
                CURRENT.with_borrow_mut(|b| b.original = !b.original);
                display()
            }
            Some("accept") => {
                if let Err(e) = accept() {
                    notify(&e.as_string().unwrap_or_default())
                }
            }
            _ => {}
        }
    })
}
#[test]
fn chinese_spaces() {
    assert_eq!(compact(" 试  题 A B 中 文 "), "试题 A B 中文")
}
