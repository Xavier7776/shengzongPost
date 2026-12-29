use super::*;

pub fn resize(grow: bool) {
    let Some(body) = find(".print-body") else {
        return;
    };
    let current = find(".font-size-value")
        .and_then(|v| v.text_content())
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(16);
    let size = (current + if grow { 1 } else { -1 }).clamp(12, 24);
    caption(".font-size-value", &size.to_string());
    let _ = body.set_attribute("style", &format!("font-size:{size}px"));
    for (button, limit) in [("grow", 24), ("shrink", 12)] {
        if let Some(el) = find(&format!("[data-action={button}]")) {
            let _ = el.toggle_attribute_with_force("disabled", size == limit);
        }
    }
}

fn active(entries: &[(Element, Element)], print: bool) {
    let bottom = print
        && doc().body().is_some_and(|b| {
            win()
                .inner_height()
                .ok()
                .and_then(|h| h.as_f64())
                .unwrap_or_default()
                + win().scroll_y().unwrap_or_default()
                >= b.scroll_height() as f64 - 50.
        });
    let index = if bottom {
        entries.len().saturating_sub(1)
    } else {
        entries
            .iter()
            .rposition(|(h, _)| {
                h.get_bounding_client_rect().top() <= if print { 120. } else { 130. }
            })
            .unwrap_or_default()
    };
    for (i, (h, a)) in entries.iter().enumerate() {
        let class = if print {
            format!(
                "toc-item toc-level-{}{}",
                &h.tag_name()[1..],
                if i == index { " toc-active" } else { "" }
            )
        } else {
            format!(
                "block text-sm pl-3 -ml-px border-l-2 transition-colors leading-relaxed {}",
                if i == index {
                    "border-blue-500 text-blue-600 font-bold"
                } else {
                    "border-transparent text-gray-500 hover:text-blue-600 hover:border-blue-300"
                }
            )
        };
        if a.class_name() != class {
            a.set_class_name(&class)
        }
    }
}

pub fn init() -> Result<(), JsValue> {
    let print = find("#print-toc").is_some();
    let root = if print { "#print-toc" } else { "#work-toc" };
    let Some(nav) = find(&format!("{root} nav")) else {
        return Ok(());
    };
    let mut entries = vec![];
    let selector = if print {
        ".print-body h1,.print-body h2,.print-body h3"
    } else {
        ".prose h2"
    };
    for (i, heading) in elements(selector).into_iter().enumerate() {
        let title = heading.text_content().unwrap_or_default();
        let id = title
            .split_whitespace()
            .collect::<Vec<_>>()
            .join("-")
            .to_lowercase()
            .replace(
                [
                    '（', '）', '(', ')', '，', ',', '。', '.', '、', '：', ':', '；', ';', '！',
                    '!', '？', '?', '《', '》', '【', '】', '[', ']', '{', '}',
                ],
                "",
            );
        let id = if !id.is_empty() && doc().get_element_by_id(&id).is_none() {
            id
        } else {
            format!("section-{i}")
        };
        heading.set_id(&id);
        let a = doc().create_element("a")?;
        a.set_attribute("href", &format!("#{id}"))?;
        a.set_text_content(Some(&title));
        nav.append_child(&a)?;
        entries.push((heading, a));
    }
    show(root, !entries.is_empty());
    if let Ok(hash) = win().location().hash() {
        if let Ok(id) = js_sys::decode_uri_component(hash.trim_start_matches('#')) {
            if let Some(el) = doc().get_element_by_id(&String::from(id)) {
                el.scroll_into_view();
            }
        }
    }
    active(&entries, print);
    listen(&win(), "scroll", move |_| active(&entries, print))
}
