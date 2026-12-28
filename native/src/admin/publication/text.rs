use super::*;
fn scalar(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        Value::Number(n) if n.is_f64() => n.as_f64().unwrap().to_string(),
        _ => v.to_string(),
    }
}
fn refs(v: &Value) -> String {
    rows(&v["claimSourceRefs"])
        .iter()
        .map(|r| format!("{}: {}", field(r, "sourceId"), field(r, "evidenceLocation")))
        .collect::<Vec<_>>()
        .join("; ")
}
fn join(v: &Value, keys: &[&str]) -> String {
    keys.iter()
        .map(|k| scalar(&v[*k]))
        .collect::<Vec<_>>()
        .join(" — ")
}
fn declaration(v: &Value) -> String {
    let mut s = format!("{} — {}", field(v, "evidenceType"), refs(v));
    if v["reproduction"].is_object() {
        s.push('\n');
        s.push_str(&join(
            &v["reproduction"],
            &["artifactUrl", "commit", "runAt", "protocol"],
        ))
    }
    s
}
pub(super) fn body(e: &Value) -> String {
    let mut parts = vec![field(e, "lead").to_owned()];
    for b in rows(&e["blocks"]) {
        parts.push(match field(b, "type") {
            "diagram" => rows(&b["steps"])
                .iter()
                .map(|s| format!("{}: {}", field(s, "title"), field(s, "description")))
                .collect::<Vec<_>>()
                .join(" "),
            "quiz" => format!("{}: {}", field(b, "question"), field(b, "explanation")),
            "code" => format!("{}\n{}", field(b, "caption"), field(b, "code")),
            "chart" => format!("{}: {}", field(b, "title"), field(b, "caption")),
            _ => field(b, "text").to_owned(),
        })
    }
    parts.push(scalar(&e["practice"]["title"]));
    parts.extend(rows(&e["practice"]["steps"]).iter().map(scalar));
    parts.extend(rows(&e["takeaways"]).iter().map(scalar));
    parts.push(scalar(&e["careerTip"]));
    for s in rows(&e["sources"]) {
        parts.push(join(s, &["title", "url"]))
    }
    if e["version"] == 2 {
        parts.push(declaration(&e["evidence"]));
        for b in rows(&e["blocks"])
            .iter()
            .filter(|b| !matches!(field(b, "type"), "code" | "heading"))
        {
            parts.push(declaration(b));
            if b["type"] == "chart" {
                let unit = field(b, "unit");
                parts.push(format!(
                    "{}; {} / {}; {unit}",
                    field(b, "dataOrigin"),
                    field(b, "xAxis"),
                    field(b, "yAxis")
                ));
                let x = &b["experiment"];
                parts.push(format!(
                    "{} — {}",
                    join(
                        x,
                        &["sampleSize", "metricDirection", "baseline", "conditions"]
                    ),
                    x["randomSeed"].as_str().unwrap_or("未报告")
                ));
                for p in rows(&b["points"]) {
                    let ci = &p["confidenceInterval"];
                    let range = if ci.is_null() {
                        "置信区间未报告".to_owned()
                    } else {
                        format!("{}–{}", scalar(&ci["low"]), scalar(&ci["high"]))
                    };
                    parts.push(format!(
                        "{}: {} {unit}; {range}; {}",
                        field(p, "label"),
                        scalar(&p["value"]),
                        refs(p)
                    ))
                }
            }
        }
        for u in rows(&e["otherUpdates"]) {
            parts.push(format!("{}\n{}", field(u, "summary"), declaration(u)))
        }
        for s in rows(&e["sources"]) {
            parts.push(format!(
                "{} — {}",
                rows(&s["authors"])
                    .iter()
                    .map(scalar)
                    .collect::<Vec<_>>()
                    .join(", "),
                join(
                    s,
                    &[
                        "organization",
                        "version",
                        "verification",
                        "checkedAt",
                        "researchQuestion",
                        "method",
                        "experimentalData",
                        "limitations"
                    ]
                )
            ))
        }
        for r in rows(&e["revisions"]) {
            parts.push(format!(
                "更正 {} / {} / {} / {}",
                r["number"],
                field(r, "correctedAt"),
                field(r, "summary"),
                field(r, "previousFingerprint")
            ))
        }
    }
    parts.join("\n\n")
}
pub(crate) fn reader(e: &Value, slug: &str) -> maud::Markup {
    use maud::html;
    html! {section data-learn-slug=(slug) data-learn-fingerprint=(fingerprint(e)){
    p{(field(e,"lead"))}
    @for b in rows(&e["blocks"]){
    @match field(b,"type"){
    "heading" if b["level"]==2=>{h2{(field(b,"text"))}},
    "heading"=>{h3{(field(b,"text"))}},
    "callout"=>{blockquote{strong{(field(b,"title"))} p{(field(b,"text"))}}},
    "quiz"=>{details{summary{(field(b,"question"))}ol{@for option in rows(&b["options"]){li{(scalar(option))}}} strong{"参考答案 · "(b["answerIndex"].as_u64().unwrap_or(0).saturating_add(1))}p{(field(b,"explanation"))}}},
    "diagram"=>{figure{strong{(field(b,"title"))}ol{@for s in rows(&b["steps"]){li{strong{(field(s,"title"))}" "(field(s,"description"))}}}figcaption{(field(b,"caption"))}}},
    "chart"=>{figure{strong{(field(b,"title"))}table{tbody{@for p in rows(&b["points"]){tr{th{(field(p,"label"))} td{(scalar(&p["value"]))" "(field(b,"unit"))}}}}}figcaption{(field(b,"caption"))}}},
    "code"=>{pre{code{(field(b,"code"))}}p{(field(b,"caption"))}},
    _=>{p{(field(b,"text"))}}
    }
    @if b["claimSourceRefs"].is_array(){small{(refs(b))}}
    }
    h2{(field(&e["practice"],"title"))}ol{@for step in rows(&e["practice"]["steps"]){li{(scalar(step))}}}p{(field(&e["practice"],"acceptance"))}
    h2{"要点回顾"}ul{@for t in rows(&e["takeaways"]){li{(scalar(t))}}}p{(field(e,"careerTip"))}
    @for u in rows(&e["otherUpdates"]){p{(field(u,"summary"))}}
    h2{"参考来源"}ol{@for s in rows(&e["sources"]){li{a href=(field(s,"url")) rel="noopener noreferrer"{(field(s,"title"))}}}}
    @for r in rows(&e["revisions"]){p{"更正 "(r["number"])" · "(field(r,"summary"))}}
    }}
}
