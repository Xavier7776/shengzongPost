//! Never attach clipboard markup to the document. Parse in an inert template,
//! then rebuild only editor semantics. Paste is one native undo operation.
use super::*;
use std::fmt::Write;
use web_sys::{DataTransfer, HtmlTemplateElement, Node};
fn escape(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
}
fn safe_url(el: &Element, key: &str) -> Option<String> {
    let raw = el.get_attribute(key)?;
    if raw.trim().is_empty() {
        return None;
    }
    let url = web_sys::Url::new_with_base(&raw, &win().location().href().ok()?).ok()?;
    match url.protocol().as_str() {
        "http:" | "https:" if url.username().is_empty() && url.password().is_empty() => {
            Some(url.href())
        }
        "mailto:" if key == "href" => Some(url.href()),
        _ => None,
    }
}
pub(crate) fn styles(el: &Element) -> Vec<&'static str> {
    let mut tags = vec![];
    let Some(e) = el.dyn_ref::<web_sys::HtmlElement>() else {
        return tags;
    };
    let style = |key: &str| e.style().get_property_value(key).unwrap_or_default();
    let w = style("font-weight");
    if w == "bold" || w.parse::<u16>().unwrap_or(0) >= 600 {
        tags.push("strong")
    }
    if style("font-style") == "italic" {
        tags.push("em")
    }
    let d = style("text-decoration-line");
    if d.contains("underline") {
        tags.push("u")
    }
    if d.contains("line-through") {
        tags.push("s")
    }
    tags
}
struct Paste {
    article: bool,
    budget: usize,
    out: String,
}
impl Paste {
    fn children(&mut self, node: &Node, level: usize) -> Option<()> {
        let list = node.child_nodes();
        for i in 0..list.length() {
            self.visit(&list.get(i)?, level + 1)?
        }
        Some(())
    }
    fn visit(&mut self, n: &Node, level: usize) -> Option<()> {
        if level > 24 || self.budget == 0 || self.out.len() > 1_000_000 {
            return None;
        }
        self.budget -= 1;
        if n.node_type() == Node::TEXT_NODE {
            escape(&mut self.out, &n.node_value().unwrap_or_default());
            return Some(());
        }
        let Some(e) = n.dyn_ref::<Element>() else {
            return Some(());
        };
        if e.namespace_uri().as_deref() != Some("http://www.w3.org/1999/xhtml")
            || e.has_attribute("hidden")
        {
            return Some(());
        }
        let raw = e.local_name();
        let mut attrs = String::new();
        let tag = match raw.as_str() {
            "script" | "style" | "meta" | "link" | "object" | "embed" | "iframe" | "template"
            | "noscript" | "button" | "textarea" | "select" | "input" | "audio" | "video"
            | "title" | "head" => return Some(()),
            "b" if e.dyn_ref::<web_sys::HtmlElement>().is_some_and(|el| {
                el.style()
                    .get_property_value("font-weight")
                    .unwrap_or_default()
                    == "normal"
            }) =>
            {
                ""
            }
            "b" => "strong",
            "i" => "em",
            "strike" | "del" => "s",
            "br" | "hr" => {
                write!(self.out, "<{raw}>").ok()?;
                return Some(());
            }
            "ol" => {
                if let Some(i) = e.get_attribute("start").and_then(|s| s.parse::<i32>().ok()) {
                    write!(attrs, " start=\"{i}\"").ok()?
                }
                "ol"
            }
            "pre" => {
                self.out.push_str("<pre><code>");
                escape(&mut self.out, &e.text_content().unwrap_or_default());
                self.out.push_str("</code></pre>");
                return Some(());
            }
            "div"
                if e.query_selector("div,p,ul,ol,table,blockquote,pre,h1,h2,h3")
                    .ok()
                    .flatten()
                    .is_none() =>
            {
                "p"
            }
            "blockquote" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "p" | "ul" | "li"
            | "strong" | "em" | "s" | "u" | "code" => &raw,
            "a" if self.article => {
                if let Some(url) = safe_url(e, "href") {
                    attrs.push_str(" href=\"");
                    escape(&mut attrs, &url);
                    attrs.push_str("\" rel=\"noopener noreferrer\"");
                    "a"
                } else {
                    ""
                }
            }
            "img" => {
                let alt = e.get_attribute("alt").unwrap_or_default();
                if self.article
                    && let Some(src) = safe_url(e, "src")
                {
                    self.out.push_str("<img src=\"");
                    escape(&mut self.out, &src);
                    self.out.push_str("\" alt=\"");
                    escape(&mut self.out, &alt);
                    self.out.push_str("\">");
                } else {
                    escape(&mut self.out, &alt)
                }
                return Some(());
            }
            "table" if !self.article => {
                let rows = e.query_selector_all("tr").ok()?;
                self.out.push_str("<pre>");
                for i in 0..rows.length() {
                    if i > 0 {
                        self.out.push('\n')
                    }
                    let cols = rows.get(i)?.dyn_into::<Element>().ok()?.children();
                    for j in 0..cols.length() {
                        if j > 0 {
                            self.out.push('\t')
                        }
                        escape(
                            &mut self.out,
                            &cols.item(j)?.text_content().unwrap_or_default(),
                        )
                    }
                }
                self.out.push_str("</pre>");
                return Some(());
            }
            "th" | "td" if self.article => {
                for k in ["rowspan", "colspan"] {
                    if let Some(v) = e
                        .get_attribute(k)
                        .and_then(|v| v.parse::<u16>().ok())
                        .filter(|n| (2..=1000).contains(n))
                    {
                        write!(attrs, " {k}=\"{v}\"").ok()?
                    }
                }
                &raw
            }
            "table" | "thead" | "tbody" | "tfoot" | "caption" | "tr" | "sup" | "sub" | "mark"
                if self.article =>
            {
                &raw
            }
            _ => "",
        };
        let extra = if matches!(tag, "" | "p" | "strong" | "em" | "s" | "u" | "a" | "code") {
            styles(e)
        } else {
            vec![]
        };
        if !tag.is_empty() {
            write!(self.out, "<{tag}{attrs}>").ok()?
        }
        for t in &extra {
            write!(self.out, "<{t}>").ok()?
        }
        self.children(n, level)?;
        for t in extra.iter().rev() {
            write!(self.out, "</{t}>").ok()?
        }
        if !tag.is_empty() {
            write!(self.out, "</{tag}>").ok()?
        }
        Some(())
    }
}
pub(crate) fn content(data: &DataTransfer, article: bool) -> Option<String> {
    let raw = data.get_data("text/html").ok()?;
    if raw.is_empty() || raw.len() > 1_000_000 {
        return None;
    }
    let tpl = doc()
        .create_element("template")
        .ok()?
        .dyn_into::<HtmlTemplateElement>()
        .ok()?;
    tpl.set_inner_html(&raw);
    let mut paste = Paste {
        out: String::new(),
        article,
        budget: 20000,
    };
    paste.children(&tpl.content(), 0)?;
    (!paste.out.trim().is_empty()).then_some(paste.out)
}
