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

fn block(b: &Value, v2: bool, sources: &[Value]) -> Option<()> {
    let kind = field(b, "type");
    match kind {
        "heading" => check((b["level"] == 2 || b["level"] == 3) && yes(b, "text", 4, 130))?,
        "paragraph" => {
            check(yes(b, "text", 120, 1500))?;
        }
        "callout" => {
            check(
                matches!(field(b, "tone"), "insight" | "warning")
                    && yes(b, "title", 4, 100)
                    && yes(b, "text", 50, 900),
            )?;
        }
        "diagram" => {
            check(
                yes(b, "title", 5, 120) && yes(b, "caption", 10, 350) && length(&b["steps"], 3, 9),
            )?;
            for s in rows(&b["steps"]) {
                check(yes(s, "title", 2, 100) && yes(s, "description", 15, 300))?;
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

    Some(())
}
pub(super) fn validate(e: &Value) -> Option<()> {
    check(inspect(e).0.is_empty())
}
// The HTTP gate and the offline command use exactly the same rules.
pub(super) fn inspect(e: &Value) -> (Vec<String>, usize) {
    if !e.is_object() {
        return (vec!["not an object".into()], 0);
    }
    let mut errors = Vec::<String>::new();
    let raw = e.to_string();
    if raw.encode_utf16().count() > 180000 || raw.contains("\\u0000") {
        return (vec!["payload exceeds size limit".into()], 0);
    }
    let v2 = e["version"] == 2;
    if !v2 && e["version"] != 1 {
        errors.push("unsupported content schema".into())
    }
    let start = field(e, "date")
        .parse::<chrono::NaiveDate>()
        .ok()
        .filter(|d| d.to_string() == field(e, "date"))
        .and_then(|d| d.and_hms_opt(0, 0, 0))
        .map(|t| t.and_utc().timestamp_millis());
    let now = chrono::Utc::now().timestamp_millis();
    for (valid, msg) in [
        (start.is_some(), "invalid date"),
        (topic(e).is_some(), "invalid topic"),
        (yes(e, "title", 12, 120), "invalid title"),
        (yes(e, "excerpt", 60, 400), "invalid excerpt"),
        (yes(e, "lead", 100, 1500), "invalid lead"),
        (yes(e, "careerTip", 60, 1000), "missing career guidance"),
        (length(&e["sources"], 2, 5), "needs 2-5 real sources"),
    ] {
        if !valid {
            errors.push(msg.into())
        }
    }
    let sources = rows(&e["sources"]);
    let mut ids = vec![];
    let mut urls = HashSet::new();
    for (i, s) in sources.iter().enumerate() {
        if !s.is_object() {
            errors.push(format!("source {i}: invalid"));
            continue;
        }
        if yes(s, "id", 2, 12) && matches(field(s, "id"), "^s[0-9]+$") && !ids.contains(&s["id"]) {
            ids.push(s["id"].clone())
        } else {
            errors.push(format!("source {i}: duplicate/invalid id"))
        }
        if s["topic"] != e["topic"] || !yes(s, "title", 8, 250) || !yes(s, "excerpt", 100, 9500) {
            errors.push(format!("source {i}: insufficient evidence"))
        }
        if !trusted(s, v2) || !urls.insert(field(s, "url")) {
            errors.push(format!("source {i}: untrusted/duplicate URL"))
        }
        let stamp = time(s, "publishedAt");
        if !start
            .zip(stamp)
            .is_some_and(|(t, p)| (t - 176 * 3600000..t + 16 * 3600000).contains(&p))
        {
            errors.push(format!("source {i}: outside last 7 days"))
        }
        if v2
            && !(strings(&s["authors"], 1, 30)
                && yes(s, "organization", 2, 300)
                && yes(s, "version", 1, 100)
                && stamp
                    .zip(time(s, "checkedAt"))
                    .is_some_and(|(p, c)| (p..=now).contains(&c))
                && matches!(field(s, "verification"), "verified" | "pending_review")
                && [
                    "researchQuestion",
                    "method",
                    "experimentalData",
                    "limitations",
                ]
                .iter()
                .all(|k| yes(s, k, 5, 1500)))
        {
            errors.push(format!("source {i}: v2 provenance"))
        }
    }
    if v2 {
        if evidence(&e["evidence"], &ids, sources, now).is_none() {
            errors.push("edition: evidence declaration / location".into())
        }
        if !e["revisions"].is_array() || rows(&e["revisions"]).len() > 20 {
            errors.push("invalid revision history".into())
        }
        let mut last = i64::MIN;
        for (i, r) in rows(&e["revisions"]).iter().enumerate() {
            let at = time(r, "correctedAt");
            if !(r["number"] == i + 1
                && at.is_some_and(|t| (last..=now).contains(&t))
                && yes(r, "summary", 10, 1000)
                && matches(field(r, "previousFingerprint"), "^[a-f0-9]{64}$"))
            {
                errors.push(format!("invalid revision {i}"))
            }
            last = at.unwrap_or(last);
        }
    }
    if !ids.contains(&e["primarySourceId"]) {
        errors.push("missing primary source".into())
    }
    if !length(&e["blocks"], 15, 50) {
        errors.push("needs 15-50 blocks".into())
    }
    let mut narrative = field(e, "lead").to_owned();
    let mut counts = HashMap::new();
    for (i, b) in rows(&e["blocks"]).iter().enumerate() {
        let kind = field(b, "type");
        *counts.entry(kind).or_insert(0) += 1;
        if block(b, v2, sources).is_none() {
            let msg = match kind {
                "heading" | "paragraph" | "callout" | "diagram" | "quiz" => kind,
                "chart" => "chart must be illustrative or have valid provenance",
                "code" => "example code",
                "" => "invalid",
                _ => "unknown component",
            };
            errors.push(format!("block {i}: {msg}"))
        }
        match kind {
            "callout" | "paragraph" => narrative.push_str(field(b, "text")),
            "diagram" => {
                for s in rows(&b["steps"]) {
                    narrative.push_str(field(s, "description"))
                }
            }
            _ => {}
        }
        if !matches!(kind, "heading" | "code") {
            let used = rows(&b["sourceIds"]);
            if !strings(&b["sourceIds"], 1, 5) || !used.iter().all(|id| ids.contains(id)) {
                errors.push(format!("block {i}: missing/verifiably invalid citations"))
            }
            if v2 && evidence(b, used, sources, now).is_none() {
                errors.push(format!("block {i}: evidence declaration / location"))
            }
        }
    }
    for (kind, min) in [
        ("heading", 5),
        ("paragraph", 8),
        ("callout", 1),
        ("diagram", 1),
        ("chart", 1),
        ("code", 1),
        ("quiz", 2),
    ] {
        if counts.get(kind).copied().unwrap_or(0) < min {
            errors.push(format!("missing block: {kind}"))
        }
    }
    let p = &e["practice"];
    if !(yes(p, "title", 6, 120)
        && p["minutes"]
            .as_i64()
            .is_some_and(|n| (15..=60).contains(&n))
        && strings(&p["steps"], 2, 6)
        && yes(p, "acceptance", 30, 800))
    {
        errors.push("practice / acceptance missing".into())
    }
    if !strings(&e["takeaways"], 3, 3) {
        errors.push("requires three takeaways".into())
    }
    if !length(&e["otherUpdates"], 1, 3)
        || rows(&e["otherUpdates"]).iter().any(|u| {
            !ids.contains(&u["sourceId"])
                || u["sourceId"] == e["primarySourceId"]
                || !yes(u, "summary", 40, 400)
                || v2 && evidence(u, std::slice::from_ref(&u["sourceId"]), sources, now).is_none()
        })
    {
        errors.push("other updates invalid".into())
    }
    let count = narrative.encode_utf16().count();
    if !(2600..=11000).contains(&count)
        || narrative
            .chars()
            .filter(|c| ('一'..='鿿').contains(c))
            .count()
            < 1600
    {
        errors.push("depth / Chinese length gate failed".into())
    }
    (errors, count)
}
