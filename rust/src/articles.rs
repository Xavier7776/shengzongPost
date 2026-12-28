//! Publication metrics are computed on the server. Only the aggregate numbers
//! are included on cards, never an extra copy of every article's HTML.
use crate::Reply;
use regex_lite::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;
static SKIP: LazyLock<[Regex; 4]> = LazyLock::new(|| {
    [r"<[^>]+>", r"&[a-zA-Z]+;", r"(?s:```.*?```)", r"`[^`]+`"].map(|s| Regex::new(s).unwrap())
});
static READ: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:阅读时间约|阅读约|预计阅读)\s*([0-9]{1,3})\s*分钟").unwrap());
static PRACTICE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:动手实验|动手实践|动手练习)\s*约?\s*([0-9]{1,3})\s*分钟").unwrap()
});

fn minutes(re: &Regex, lead: &str) -> Option<u32> {
    re.captures(lead)
        .and_then(|c| c[1].parse::<u32>().ok())
        .filter(|&v| v > 0)
}

pub fn stats(input: &Value) -> Reply {
    let raw = input["content"].as_str().unwrap_or_default();
    let mut text = raw.to_owned();
    for re in SKIP.iter() {
        if let std::borrow::Cow::Owned(next) = re.replace_all(&text, " ") {
            text = next
        }
    }
    let mut chinese = 0usize;
    let mut english = 0usize;
    let mut counted = false;
    for c in text.chars() {
        if ('\u{4e00}'..='\u{9fa5}').contains(&c) {
            chinese += 1;
            counted = false;
        } else if c.is_whitespace() || c == '\u{feff}' {
            counted = false;
        } else if !counted && c.is_ascii_alphabetic() {
            english += 1;
            counted = true;
        }
    }
    let mut read = None;
    let mut practice = None;
    if input["lesson"] == true {
        let lead = String::from_utf16_lossy(&raw.encode_utf16().take(380).collect::<Vec<_>>());
        read = minutes(&READ, &lead);
        practice = minutes(&PRACTICE, &lead);
    }
    let estimate = (chinese + 2 * english).div_ceil(400).max(1);
    Ok(
        json!({"totalWords":chinese+english,"minutes":read.map_or(estimate,|m|m as usize),"practiceMinutes":practice}),
    )
}

pub fn filter(input: &Value) -> Reply {
    let tag = input["tag"].as_str().map(str::trim).filter(|s| {
        !s.is_empty()
            && input["tag"]
                .as_str()
                .unwrap_or_default()
                .encode_utf16()
                .count()
                <= 100
    });
    let digits: String = input["page"]
        .as_str()
        .unwrap_or_default()
        .trim_start()
        .trim_start_matches('+')
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    let page = digits.parse::<u32>().unwrap_or(1).max(1);
    Ok(json!({"page":page,"tag":tag}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_prose_without_inline_or_fenced_code() {
        let input =
            json!({"content":"<div>Rust 与 TypeScript</div>&nbsp;`隐藏` ```sh\nskip me\n```"});
        assert_eq!(
            stats(&input).unwrap(),
            json!({"totalWords":3,"minutes":1,"practiceMinutes":null})
        );
        let lesson = json!({"content":"阅读约 8 分钟，动手练习约 20 分钟","lesson":true});
        assert_eq!(stats(&lesson).unwrap()["minutes"], 8);
        assert_eq!(stats(&lesson).unwrap()["practiceMinutes"], 20);
        assert_eq!(
            stats(&json!({"content":"中".repeat(401)})).unwrap()["minutes"],
            2
        );
    }
}
