use super::*;
use std::collections::{HashMap, HashSet};
fn matches(s: &str, re: &str) -> bool {
    regex_lite::Regex::new(re).unwrap().is_match(s)
}
fn size(s: &str, a: usize, b: usize) -> bool {
    s.trim().encode_utf16().count() >= a && s.encode_utf16().count() <= b
}
fn length(v: &Value, a: usize, b: usize) -> bool {
    (a..=b).contains(&rows(v).len())
}
fn strings(v: &Value, a: usize, b: usize) -> bool {
    length(v, a, b)
        && rows(v)
            .iter()
            .all(|v| size(v.as_str().unwrap_or(""), 1, 500))
}
fn time(v: &Value, k: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(field(v, k))
        .ok()
        .map(|d| d.timestamp_millis())
}
fn check(pass: bool) -> Option<()> {
    pass.then_some(())
}
fn yes(v: &Value, k: &str, a: usize, b: usize) -> bool {
    size(field(v, k), a, b)
}
fn trusted(s: &Value, v2: bool) -> bool {
    let url = field(s, "url");
    let version = field(s, "version");
    if !size(url, 25, 1200) {
        return false;
    }
    match field(s, "kind") {
        "arxiv" if v2 => {
            matches(version, r"^v[1-9]\d*$")
                && url.ends_with(version)
                && matches(
                    url,
                    r"^https://arxiv\.org/abs/(?:[0-9]{4}\.[0-9]{4,5}|[a-z-]+/[0-9]{7})v[1-9][0-9]*$",
                )
        }
        "arxiv" => matches(url, r"^https://arxiv\.org/abs/[a-zA-Z0-9./-]+$"),
        "github_release" => {
            matches(
                url,
                r"^https://github\.com/[a-zA-Z0-9_.-]+/[a-zA-Z0-9_.-]+/releases/tag/[^/?#\\\s]+$",
            ) && (!v2
                || url.rsplit('/').next().is_some_and(|tag| {
                    url::form_urlencoded::parse(format!("v={}", tag.replace('+', "%2B")).as_bytes())
                        .next()
                        .is_some_and(|p| p.1 == version)
                }))
        }
        _ => false,
    }
}
fn refs(v: &Value, ids: &[Value], sources: &[Value], kind: &str) -> bool {
    length(&v["claimSourceRefs"], 1, 5)
        && rows(&v["claimSourceRefs"]).iter().all(|r| {
            yes(r, "evidenceLocation", 2, 250)
                && ids.contains(&r["sourceId"])
                && sources.iter().any(|s| {
                    s["id"] == r["sourceId"]
                        && (kind == "teaching_example" || s["verification"] == "verified")
                        && match kind {
                            "paper_report" => s["kind"] == "arxiv",
                            "release_report" => s["kind"] == "github_release",
                            _ => true,
                        }
                })
        })
}
fn evidence(v: &Value, ids: &[Value], sources: &[Value], now: i64) -> Option<()> {
    let kind = field(v, "evidenceType");
    check(refs(v, ids, sources, kind))?;
    if kind == "site_reproduction" {
        let r = &v["reproduction"];
        let url = field(r, "artifactUrl");
        let commit = field(r, "commit");
        check(
            matches(commit, "^[a-f0-9]{40}$")
                && matches(
                    url,
                    r"^https://github\.com/[a-zA-Z0-9_.-]+/[a-zA-Z0-9_.-]+/blob/[a-f0-9]{40}/[a-zA-Z0-9_./-]+$",
                )
                && url.contains(&format!("/blob/{commit}/"))
                && !url.contains("/../")
                && size(url, 25, 1200)
                && time(r, "runAt")? <= now
                && yes(r, "protocol", 20, 1500),
        )
    } else {
        check(
            matches!(kind, "teaching_example" | "paper_report" | "release_report")
                && v.get("reproduction").is_none(),
        )
    }
}
fn chart(b: &Value, v2: bool, sources: &[Value]) -> Option<()> {
    check(
        yes(b, "title", 5, 120)
            && yes(b, "caption", 15, 350)
            && yes(b, "unit", 1, 24)
            && length(&b["points"], 2, 9),
    )?;
    if v2 {
        let typ = match field(b, "dataOrigin") {
            "illustrative" => "teaching_example",
            "paper" => "paper_report",
            "reproduced" => "site_reproduction",
            _ => return None,
        };
        let x = &b["experiment"];
        check(
            b["evidenceType"] == typ
                && b.get("illustrative").is_none()
                && yes(b, "xAxis", 2, 100)
                && yes(b, "yAxis", 2, 100)
                && yes(x, "sampleSize", 2, 300)
                && yes(x, "baseline", 2, 300)
                && yes(x, "conditions", 20, 1500)
                && matches!(field(x, "metricDirection"), "higher" | "lower")
                && (x.get("randomSeed") == Some(&Value::Null) || yes(x, "randomSeed", 1, 200)),
        )?
    } else {
        check(b["illustrative"] == true)?
    }
    let mut labels = HashSet::new();
    for p in rows(&b["points"]) {
        let value = p["value"].as_f64()?;
        check((0.0..=1e6).contains(&value) && yes(p, "label", 1, 40))?;
        if v2 {
            let range = p.get("confidenceInterval")?;
            check(
                labels.insert(field(p, "label"))
                    && refs(p, rows(&b["sourceIds"]), sources, field(b, "evidenceType"))
                    && (range.is_null()
                        || range["low"].as_f64()? <= value && range["high"].as_f64()? >= value),
            )?
        }
    }
    Some(())
}
pub(super) fn validate(e: &Value) -> Option<()> {
    let v2 = e["version"] == 2;
    let date = field(e, "date").parse::<chrono::NaiveDate>().ok()?;
    let start = date.and_hms_opt(0, 0, 0)?.and_utc().timestamp_millis();
    let now = chrono::Utc::now().timestamp_millis();
    let raw = e.to_string();
    check(
        (v2 || e["version"] == 1)
            && raw.encode_utf16().count() <= 180000
            && !raw.contains("\\u0000")
            && date.to_string() == field(e, "date")
            && topic(e).is_some()
            && yes(e, "title", 12, 120)
            && yes(e, "excerpt", 60, 400)
            && yes(e, "lead", 100, 1500)
            && yes(e, "careerTip", 60, 1000)
            && length(&e["sources"], 2, 5),
    )?;
    let sources = rows(&e["sources"]);
    let mut ids = vec![];
    let mut urls = HashSet::new();
    for s in sources {
        let stamp = time(s, "publishedAt")?;
        check(
            yes(s, "id", 2, 12)
                && matches(field(s, "id"), "^s[0-9]+$")
                && !ids.contains(&s["id"])
                && s["topic"] == e["topic"]
                && yes(s, "title", 8, 250)
                && yes(s, "excerpt", 100, 9500)
                && trusted(s, v2)
                && urls.insert(field(s, "url"))
                && (start - 176 * 3600000..start + 16 * 3600000).contains(&stamp),
        )?;
        ids.push(s["id"].clone());
        if v2 {
            check(
                strings(&s["authors"], 1, 30)
                    && yes(s, "organization", 2, 300)
                    && yes(s, "version", 1, 100)
                    && (stamp..=now).contains(&time(s, "checkedAt")?)
                    && matches!(field(s, "verification"), "verified" | "pending_review")
                    && [
                        "researchQuestion",
                        "method",
                        "experimentalData",
                        "limitations",
                    ]
                    .iter()
                    .all(|k| yes(s, k, 5, 1500)),
            )?
        }
    }
    if v2 {
        evidence(&e["evidence"], &ids, sources, now)?;
        let history = e["revisions"].as_array()?;
        check(history.len() <= 20)?;
        let mut last = i64::MIN;
        for (i, r) in history.iter().enumerate() {
            let at = time(r, "correctedAt")?;
            check(
                r["number"] == i + 1
                    && (last..=now).contains(&at)
                    && yes(r, "summary", 10, 1000)
                    && matches(field(r, "previousFingerprint"), "^[a-f0-9]{64}$"),
            )?;
            last = at
        }
    }
    check(ids.contains(&e["primarySourceId"]) && length(&e["blocks"], 15, 50))?;
    let mut narrative = field(e, "lead").to_owned();
    let mut counts = HashMap::new();
    for b in rows(&e["blocks"]) {
        let kind = field(b, "type");
        *counts.entry(kind).or_insert(0) += 1;
        if !matches!(kind, "heading" | "code") {
            let used = rows(&b["sourceIds"]);
            check(strings(&b["sourceIds"], 1, 5) && used.iter().all(|id| ids.contains(id)))?;
            if v2 {
                evidence(b, used, sources, now)?
            }
        }
        match kind {
            "heading" => check((b["level"] == 2 || b["level"] == 3) && yes(b, "text", 4, 130))?,
            "paragraph" => {
                check(yes(b, "text", 120, 1500))?;
                narrative.push_str(field(b, "text"))
            }
            "callout" => {
                check(
                    matches!(field(b, "tone"), "insight" | "warning")
                        && yes(b, "title", 4, 100)
                        && yes(b, "text", 50, 900),
                )?;
                narrative.push_str(field(b, "text"))
            }
            "diagram" => {
                check(
                    yes(b, "title", 5, 120)
                        && yes(b, "caption", 10, 350)
                        && length(&b["steps"], 3, 9),
                )?;
                for s in rows(&b["steps"]) {
                    check(yes(s, "title", 2, 100) && yes(s, "description", 15, 300))?;
                    narrative.push_str(field(s, "description"))
                }
            }
            "chart" => chart(b, v2, sources)?,
            "code" => check(
                yes(b, "language", 1, 20)
                    && yes(b, "code", 50, 6000)
                    && yes(b, "caption", 15, 300)
                    && b["illustrative"] == true,
            )?,
            "quiz" => check(
                yes(b, "question", 20, 350)
                    && strings(&b["options"], 2, 5)
                    && b["answerIndex"].as_u64()? < rows(&b["options"]).len() as u64
                    && yes(b, "explanation", 40, 550),
            )?,
            _ => return None,
        }
    }
    for (kind, count) in [
        ("heading", 5),
        ("paragraph", 8),
        ("callout", 1),
        ("diagram", 1),
        ("chart", 1),
        ("code", 1),
        ("quiz", 2),
    ] {
        check(*counts.get(kind)? >= count)?
    }
    let p = &e["practice"];
    check(
        yes(p, "title", 6, 120)
            && (15..=60).contains(&p["minutes"].as_i64()?)
            && strings(&p["steps"], 2, 6)
            && yes(p, "acceptance", 30, 800)
            && strings(&e["takeaways"], 3, 3)
            && length(&e["otherUpdates"], 1, 3),
    )?;
    for u in rows(&e["otherUpdates"]) {
        check(
            ids.contains(&u["sourceId"])
                && u["sourceId"] != e["primarySourceId"]
                && yes(u, "summary", 40, 400),
        )?;
        if v2 {
            evidence(u, std::slice::from_ref(&u["sourceId"]), sources, now)?
        }
    }
    check(
        (2600..=11000).contains(&narrative.encode_utf16().count())
            && narrative
                .chars()
                .filter(|c| ('\u{4e00}'..='\u{9fff}').contains(c))
                .count()
                >= 1600,
    )
}
