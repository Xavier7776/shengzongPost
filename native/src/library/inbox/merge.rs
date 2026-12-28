use super::*;
use std::collections::HashSet;
use unicode_normalization::UnicodeNormalization;
fn clean(s: &str) -> String {
    s.nfc()
        .collect::<String>()
        .trim()
        .trim_end_matches(['。', '！', '？'])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
fn plain(n: &Value) -> String {
    let mut body = String::new();
    collection::plain(n, &mut body);
    body
}
fn text(s: &str) -> Value {
    json!({"type":"text","text":s})
}
fn paragraph(s: &str) -> Value {
    json!({"type":"paragraph","content":[text(s)]})
}
fn label(s: &str, t: &str) -> Value {
    json!({"type":"paragraph","content":[{"type":"text","text":s,"marks":[{"type":"bold"}]},text(t)]})
}
pub(super) fn apply(note: &mut Value, a: &Value, img: &str) -> Result<()> {
    if !a["points"].is_array() || !a["quiz"].is_array() {
        return Err(invalid());
    }
    let lines: HashSet<_> = plain(&note["body"]).lines().map(clean).collect();
    let mut facts = lines.clone();
    let mut novel = |s: &str| {
        let k = clean(s);
        !k.is_empty() && facts.insert(k)
    };
    let points = rows(&a["points"])
        .iter()
        .filter_map(Value::as_str)
        .filter(|s| novel(s))
        .map(|s| json!({"type":"listItem","content":[paragraph(s)]}))
        .collect::<Vec<_>>();
    let old = rows(&note["body"]["content"]);
    let mut extra = vec![];
    let summary = field(a, "summary");
    if novel(summary) {
        extra.push(json!({"type":"blockquote","content":[label("AI 提炼",&format!("　图 {}",img[..4].to_ascii_uppercase())),paragraph(summary)]}))
    }
    if !points.is_empty() {
        let heading = field(a, "heading");
        if !old
            .iter()
            .any(|v| v["type"] == "heading" && clean(&plain(v)) == clean(heading))
        {
            extra.push(json!({"type":"heading","attrs":{"level":2},"content":[text(if heading.is_empty(){"核心概念"}else{heading})]}));
        }
        extra.push(json!({"type":"bulletList","content":points}))
    }
    let code = field(a, "code");
    if !code.trim().is_empty()
        && !old
            .iter()
            .any(|v| v["type"] == "codeBlock" && plain(v).trim() == code.trim())
    {
        extra.push(json!({"type":"codeBlock","content":[text(code)]}))
    }
    for (key, prefix) in [("explanation", "AI 补充　"), ("uncertain", "待核对　")] {
        let s = field(a, key);
        if !s.trim().is_empty()
            && !lines.contains(&clean(&format!("{prefix}{s}")))
            && (key == "uncertain" || novel(s))
        {
            extra.push(label(prefix, s))
        }
    }
    let mut nodes = if old.len() == 1
        && old[0]["type"] == "paragraph"
        && plain(&old[0]).trim_end_matches('\n').is_empty()
        && !extra.is_empty()
    {
        vec![]
    } else {
        old.to_vec()
    };
    nodes.extend(extra);
    note["body"]["content"] = nodes.into();
    let quiz = note["quiz"].as_array_mut().ok_or_else(invalid)?;
    for q in rows(&a["quiz"]) {
        if quiz.len() < 100
            && !quiz
                .iter()
                .any(|item| clean(field(item, "question")) == clean(field(q, "question")))
        {
            quiz.push(q.clone())
        }
    }
    for k in ["title", "folder"] {
        let v = field(note, k).trim();
        note[k] = if v.is_empty() { a[k].clone() } else { v.into() };
    }
    Ok(())
}
#[test]
fn merge_once() {
    let mut d = json!({"title":"原题","folder":"","body":{"type":"doc","content":[{"type":"paragraph"}]},"quiz":[]});
    let a = json!({"title":"标题","folder":"学习","points":["例子 B","例子 B。"],"quiz":[{"question":"问题？","answer":"答案"}],"code":"x=1","summary":"概要","explanation":"补充","uncertain":"确认细节"});
    apply(&mut d, &a, "1234").ok().unwrap();
    assert_eq!(d["title"], "原题");
    assert_eq!(d["folder"], "学习");
    assert_eq!(
        d["body"]["content"][2]["content"].as_array().unwrap().len(),
        1
    );
    let first = d.clone();
    apply(&mut d, &a, "3456").ok().unwrap();
    assert_eq!(first, d);
}
