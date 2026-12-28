use serde_json::Value;

pub fn uuid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

fn date(s: &str) -> bool {
    if s.len() != 10
        || !s.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 4 | 7) {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
    {
        return false;
    }
    let year = s[..4].parse::<u32>().unwrap_or_default();
    let month = s[5..7].parse::<usize>().unwrap_or_default();
    let day = s[8..].parse::<u32>().unwrap_or_default();
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = [
        0,
        31,
        28 + u32::from(leap),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    (1900..=2100).contains(&year) && day > 0 && day <= *days.get(month).unwrap_or(&0)
}

pub fn valid_grade(data: &Value) -> bool {
    let (Some(id), Some(day), Some(count), Some(correct)) = (
        data["id"].as_str(),
        data["day"].as_str(),
        data["count"].as_u64(),
        data["correct"].as_u64(),
    ) else {
        return false;
    };
    if !date(day) || !(1..=2147483647).contains(&count) || correct > count {
        return false;
    }
    // Imported daily totals use a device UUID followed by the local calendar date.
    (count == 1 && uuid(id))
        || id
            .strip_suffix(day)
            .and_then(|v| v.strip_suffix(':'))
            .is_some_and(uuid)
}

pub fn valid_batch(data: &Value) -> bool {
    let (Some(grades), Some(links)) = (data["grades"].as_array(), data["links"].as_object()) else {
        return false;
    };
    grades.len() <= 200
        && links.len() <= 200
        && grades.iter().all(valid_grade)
        && links
            .iter()
            .all(|(q, n)| uuid(q) && n.as_str().is_some_and(uuid))
}

#[cfg(feature = "web")]
pub fn view(name: &str) -> &str {
    match name {
        "notes" | "bank" | "mistakes" | "practice" => name,
        _ => "home",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn import_and_single_grade() {
        let id = "07000000-4567-4000-abcd-987654321abc";
        let mut item = json!({"id": id, "day":"2024-02-29","count":1,"correct":0});
        assert!(valid_grade(&item));
        item["count"] = 2.into();
        assert!(!valid_grade(&item));
        item["id"] = format!("{id}:2024-02-29").into();
        assert!(valid_grade(&item));
        item["correct"] = 3.into();
        assert!(!valid_grade(&item));
        for d in [
            "2023-02-29",
            "1900-02-29",
            "2030-03-32",
            "2026-十月",
            "2024-00-02",
        ] {
            assert!(!date(d))
        }
    }
}
