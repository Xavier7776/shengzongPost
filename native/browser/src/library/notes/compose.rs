use super::learn::{data, f, list};
use super::*;
use maud::html;
pub(super) async fn action(op: &str, host: &Element) -> Outcome<()> {
    let editor = el("#note-editor")?;
    if op == "format" {
        let source = editor
            .dyn_ref::<HtmlElement>()
            .ok_or("无法读取正文")?
            .inner_text();
        let generation = GENERATION.get();
        let v = collection("format", json!({"text":source})).await?;
        if generation != GENERATION.get() {
            return Err("内容已改变，请重新排版。".into());
        }
        let lines: Vec<_> = source.lines().filter(|s| !s.trim().is_empty()).collect();
        if lines.len() != list(&v["kinds"]).len() {
            return Err("原文段落需要拆分，已保留原排版。".into());
        }
        if !win()
            .confirm_with_message("按原文重新排版？将替换当前文字样式，原版本可从历史记录恢复。")?
        {
            return Ok(());
        }
        save().await?;
        let markup = html! {@for (line,k) in lines.iter().zip(list(&v["kinds"])){
        @match k.as_str().unwrap_or(""){"title"|"heading"=>{h2{(line)}},"question"=>{p{strong{(line)}}},"answer"=>{blockquote{p{(line)}}},"bullet"=>{ul{li{(line)}}},"code"=>{pre{(line)}},_=>{p{(line)}}}
        }};
        editor.set_inner_html(&markup.into_string());
        if value("#note-title").is_empty() {
            assign("#note-title", f(&v, "title"))
        }
        if value("#folder").is_empty() {
            assign("#folder", f(&v, "folder"))
        }
    } else if op == "analyze" {
        let zoom = el("#zoom")?.dyn_into::<HtmlDialogElement>()?;
        zoom.close();
        learn::tab("截图").await?;
        let panel = el("#analysis")?;
        let body = editor
            .text_content()
            .unwrap_or_default()
            .chars()
            .take(3000)
            .collect::<String>();
        let v=collection("analyze",json!({"id":id(host),"imageId":attr(&zoom,"data-selected"),"style":value("#ai-style"),"context":body})).await?;
        set(&panel, "data-analysis", v.to_string());
        panel.set_inner_html(
            &html! {div.study-card{strong{(f(&v,"title"))}p{(f(&v,"summary"))}
            @for s in list(&v["points"]){p{(s.as_str().unwrap_or(""))}}
            pre{(f(&v,"code"))}p{(f(&v,"explanation"))}small{(f(&v,"uncertain"))}
            button.primary data-learn="use"{"插入笔记"}}}
            .into_string(),
        );
        return Ok(());
    } else {
        let panel = el("#analysis")?;
        let v = data(&panel, "data-analysis");
        if v.is_null() {
            return Err("请重新分析".into());
        }
        let markup = html! {blockquote{p{strong{"AI 提炼"}}p{(f(&v,"summary"))}}
        @if v["heading"]!=""{h2{(f(&v,"heading"))}}
        @for s in list(&v["points"]){p{(s.as_str().unwrap_or(""))}}
        @if v["code"]!=""{pre{(f(&v,"code"))}}
        @if v["explanation"]!=""{p{(f(&v,"explanation"))}}
        @if v["uncertain"]!=""{p{"待核对 · "(f(&v,"uncertain"))}}};
        editor.insert_adjacent_html("beforeend", &markup.into_string())?;
        let mut q = list(&data(host, "data-quiz")).to_vec();
        for n in list(&v["quiz"]) {
            if !q.contains(n) && q.len() < 100 {
                q.push(n.clone())
            }
        }
        set(host, "data-quiz", json!(q));
        panel.set_text_content(None)
    }
    set(&editor, "data-edited", true);
    changed();
    save().await
}
