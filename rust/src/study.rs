//! Shared normalization for the web planner, imported backups and private writes.
use crate::calendar;
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn string(v: &Value, max: usize) -> Option<&str> {
    let s = v.as_str()?;
    let t = s.trim_matches(|c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'));
    (!t.is_empty() && s.encode_utf16().count() <= max && !s.contains('\0')).then_some(t)
}

pub fn id(v: &Value) -> bool {
    let Some((source, id)) = v.as_str().and_then(|s| s.split_once(':')) else {
        return false;
    };
    (source.eq_ignore_ascii_case("web") || source.eq_ignore_ascii_case("android"))
        && (1..=180).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub fn entry(v: &Value, identified: bool) -> Option<Value> {
    let title = string(&v["title"], 160)?;
    let track = v["track"].as_str()?;
    let outcome = v["outcome"].as_str()?;
    let minutes = v["minutes"].as_u64()?;
    let date = v["date"].as_str()?;
    let note = v["note"].as_str()?;
    let review = v["review"].as_bool()?;
    if !matches!(
        track,
        "algorithm" | "backend" | "ai" | "project" | "hardware" | "other"
    ) || !matches!(outcome, "independent" | "hinted" | "again")
        || !(1..=600).contains(&minutes)
        || !calendar::calendar_date(date)
        || note.encode_utf16().count() > 4000
        || note.contains('\0')
    {
        return None;
    }
    let mut record = json!({"title":title,"track":track,"outcome":outcome,"minutes":minutes,"date":date,"note":note,"review":review});
    if identified {
        if !id(&v["id"]) || v["recordedAt"].as_u64()? > 253402300799999 {
            return None;
        }
        record["id"] = v["id"].clone();
        record["recordedAt"] = v["recordedAt"].clone();
    }
    Some(record)
}

fn duration(v: &Value) -> Option<u64> {
    v.as_u64().filter(|n| (1..=1440).contains(n))
}
pub fn day(v: &Value) -> Option<Value> {
    let minutes = v.get("minutes")?;
    if !minutes.is_null() && minutes.as_u64()? > 1440 {
        return None;
    }
    let mode = v["mode"].as_str()?;
    let focus = v["focus"].as_str()?;
    if !matches!(mode, "normal" | "busy" | "rest")
        || !matches!(
            focus,
            "balanced" | "algorithm" | "backend" | "ai" | "project" | "hardware"
        )
    {
        return None;
    }
    let extra = v.get("extra")?;
    let extra = if extra.is_null() {
        Value::Null
    } else {
        json!({"title":string(&extra["title"],120)?,"minutes":duration(&extra["minutes"])?})
    };
    Some(json!({"minutes":minutes,"mode":mode,"focus":focus,"extra":extra}))
}

fn deferred(v: &Value) -> Option<Value> {
    let id = v["id"].as_str()?;
    let minutes = duration(&v["minutes"])?;
    if id == "custom" {
        return Some(json!({"id":id,"title":string(&v["title"],120)?,"minutes":minutes}));
    }
    if id.len() > 32 {
        return None;
    }
    let mut parts = id.split('-');
    if !matches!(parts.next()?, "lc" | "hw" | "java" | "project") {
        return None;
    }
    let num = parts.next()?;
    if num.is_empty()
        || !num.bytes().all(|b| b.is_ascii_digit())
        || !matches!(parts.next(), None | Some("read" | "lab" | "recall"))
        || parts.next().is_some()
    {
        return None;
    }
    let mut task = json!({"id":id,"minutes":minutes});
    if v["practice"] == true {
        task["practice"] = true.into()
    }
    Some(task)
}

pub fn plan(v: &Value) -> Option<Value> {
    let start = v["startDate"].as_str()?;
    let days = v["days"].as_object()?;
    if !calendar::date(start) || days.len() > 730 {
        return None;
    }
    let rest = match v.get("sundayRest") {
        None => false,
        Some(flag) => flag.as_bool()?,
    };
    let mut result = json!({"startDate":start,"weekdayMinutes":duration(&v["weekdayMinutes"])?,
       "weekendMinutes":duration(&v["weekendMinutes"])?,"sundayRest":rest,"days":{}});
    for (date, item) in days {
        if !calendar::date(date) {
            return None;
        }
        result["days"][date] = day(item)?;
    }
    if let Some(value) = v.get("pauses") {
        let pauses = value.as_object()?;
        if pauses.len() > 730 {
            return None;
        }
        for (date, tasks) in pauses {
            let tasks = tasks.as_array()?;
            if !calendar::date(date) || tasks.len() > 12 {
                return None;
            }
            let mut seen = BTreeSet::new();
            let mut items = Vec::new();
            for item in tasks {
                if !seen.insert(item["id"].as_str()?) {
                    return None;
                }
                items.push(deferred(item)?)
            }
            result["pauses"][date] = Value::Array(items)
        }
    }
    Some(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plan_normalizes_and_rejects_duplicate_deferrals() {
        let mut data = json!({"startDate":"2028-02-29","weekdayMinutes":30,"weekendMinutes":10,"days":{},"pauses":{"2028-03-01":[{"id":"java-7-lab","minutes":4},{"id":"custom","minutes":5,"title":" 写笔记 "}] }});
        let saved = plan(&data).unwrap();
        assert_eq!(saved["pauses"]["2028-03-01"][1]["title"], "写笔记");
        data["pauses"]["2028-03-01"][1]["id"] = "java-7-lab".into();
        assert!(plan(&data).is_none());
    }
    #[test]
    fn records_have_separate_year_limits_and_validate_utf16() {
        let mut v = json!({"title":"  练习  ","date":"1800-02-28","outcome":"again","track":"other","minutes":10,"note":"","review":true,"recordedAt":0,"id":"android:abc"});
        assert_eq!(entry(&v, true).unwrap()["title"], "练习");
        v["title"] = "🌊".repeat(81).into();
        assert!(entry(&v, true).is_none());
    }
}
