use super::*;
use pulldown_cmark::{Options, Parser, html::push_html};

// The rich text editor stores HTML. Older articles, projects and skills
// contain Markdown. Both paths go through the same allowlist after parsing.
pub(crate) fn render(text: &str, markdown: bool) -> Markup {
    let mut html = String::new();
    let body = if markdown || !text.trim_start().starts_with('<') {
        push_html(
            &mut html,
            Parser::new_ext(
                text,
                Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS,
            ),
        );
        &html
    } else {
        text
    };
    PreEscaped(clean(body))
}
pub(crate) fn clean(body: &str) -> String {
    ammonia::Builder::default()
        .add_generic_attributes(["class"])
        .add_tags(["mark", "u", "strike", "iframe"])
        .add_tag_attributes("iframe", ["src", "allowfullscreen", "title"])
        .add_tag_attributes(
            "div",
            [
                "data-video-embed",
                "data-src",
                "data-provider",
                "data-compare",
                "data-before",
                "data-after",
            ],
        )
        .attribute_filter(|tag, attr, value| {
            if tag == "iframe" && attr == "src" {
                mindstack::video::embed(value).map(std::borrow::Cow::Owned)
            } else {
                Some(std::borrow::Cow::Borrowed(value))
            }
        })
        .add_tag_attributes("td", ["colspan", "rowspan"])
        .add_tag_attributes("th", ["colspan", "rowspan"])
        .add_tag_attributes("ol", ["start"])
        .add_tag_attributes("img", ["loading", "decoding"])
        .clean(body)
        .to_string()
}
#[test]
fn video_policy() {
    let v = clean(
        r#"<iframe src="https://youtu.be/AbcdEFg_012" srcdoc="bad" onload="bad"></iframe><iframe src="https://bad.example/"></iframe>"#,
    );
    assert!(v.contains("https://www.youtube.com/embed/AbcdEFg_012") && !v.contains("bad"));
    assert!(
        clean(r#"<iframe src="https://www.bilibili.com/video/BV1234567890/"></iframe>"#)
            .contains("player.bilibili.com/player.html?bvid=BV1234567890")
    );
}

fn size(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1048576 => format!("{:.1} KB", bytes as f64 / 1024.),
        _ => format!("{:.1} MB", bytes as f64 / 1048576.),
    }
}
pub(super) fn attachments(items: &[Value]) -> Markup {
    let files: Vec<_> = items
        .iter()
        .filter(|v| !media(field(v, "url")).is_empty())
        .collect();
    html! {@if !files.is_empty(){
        div class="mt-12 border-t border-gray-100 pt-8"{
            p class="text-[10px] font-black uppercase tracking-widest text-gray-600 mb-3"{"附件 · "(files.len())" 份"}
            div class="flex flex-col gap-2"{
                @for file in files{
                    @let name=field(file,"filename");
                    @let bytes=file["size"].as_u64().unwrap_or_default();
                    @let pdf=bytes==0 && name.to_lowercase().ends_with(".pdf");
                    @let download=(bytes>0).then(||if name.contains('.') {name.to_owned()}else{format!("{name}.md")});
                    @let url=field(file,"url");
                    @let href=match &download{Some(name) if super::asset::allowed(url).is_some()=>format!("/api/download?url={}&filename={}",segment(url),segment(name)),_=>url.to_owned()};
                    a href=(href) target="_blank" rel="noopener noreferrer" download=[download] class="flex items-center gap-3 px-4 py-3 bg-orange-50 hover:bg-orange-100 border border-orange-200 rounded-xl transition-colors group"{
                        (icon(if bytes>0{"download"}else if pdf{"file-text"}else{"external-link"},if pdf{"w-4 h-4 text-red-400 flex-shrink-0"}else{"w-4 h-4 text-orange-400 flex-shrink-0"}))
                        span class="flex-1 text-sm font-medium text-orange-700 truncate group-hover:underline"{(name)}
                        span class=(if pdf{"text-[10px] text-red-400 flex-shrink-0"}else{"text-[10px] text-orange-400 flex-shrink-0"}){
                            @if bytes>0{(size(bytes))}@else if pdf{"PDF"}@else{"外链 ↗"}
                        }
                    }
                }
            }
        }
    }}
}
#[test]
fn sanitized_formats() {
    for (text, md) in [
        ("<p>text</p><script>unsafe()</script>", false),
        ("## text\n\n[link](javascript:unsafe)", true),
    ] {
        let body = render(text, md).into_string();
        assert!(body.contains("text") && !body.contains("unsafe"));
    }
    assert!(
        render("**bold**", false)
            .into_string()
            .contains("<strong>bold</strong>")
    );
    assert!(
        attachments(&[json!({"url":"javascript:unsafe"})])
            .into_string()
            .is_empty()
    );
}
#[test]
fn compare_blocks_are_sanitized() {
    let out = clean(
        r#"<div data-compare="" data-before="前" data-after="后"><img src="/a.png"><img src="/b.png"><script>x()</script></div>"#,
    );
    assert!(out.contains("data-compare"));
    assert!(out.contains("data-before=\"前\""));
    assert!(out.contains("data-after=\"后\""));
    assert!(!out.contains("<script"));
}
