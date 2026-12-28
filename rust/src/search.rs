use crate::Reply;
use serde_json::{Value, json};

fn integer(value: &str, max: u32) -> Result<u32, &'static str> {
    if value.bytes().all(|c| c.is_ascii_digit()) {
        if let Ok(n) = value.parse::<u32>() {
            if (1..=max).contains(&n) {
                return Ok(n);
            }
        }
    }
    Err("页码或每页数量超出范围")
}

pub fn parse(params: &Value) -> Reply {
    let get = |key: &str| params[key].as_str();
    let q = get("q")
        .unwrap_or("")
        .trim_matches(|c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'));
    let kind = get("type").unwrap_or("all");
    let sort = get("sort").unwrap_or("relevance");
    if q.encode_utf16().count() > 120 || q.contains('\0') {
        return Err("关键词最多 120 字符，且不能包含空字符");
    }
    if !matches!(kind, "all" | "post" | "skill" | "gallery") {
        return Err("无效的搜索分类");
    }
    if !matches!(sort, "relevance" | "newest") {
        return Err("无效的排序方式");
    }
    let page = integer(get("page").unwrap_or("1"), i32::MAX as u32)?;
    let size = integer(get("pageSize").or_else(|| get("limit")).unwrap_or("20"), 50)?;
    Ok(json!({"q":q,"type":kind,"sort":sort,"page":page,"pageSize":size}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn query_contract() {
        assert_eq!(
            parse(&json!({"q":"  知屿  ","limit":"5"})).unwrap(),
            json!({"q":"知屿","type":"all","page":1,"sort":"relevance","pageSize":5})
        );
        assert!(parse(&json!({"q":"😀".repeat(61)})).is_err());
        for bad in ["0", "-1", "1.1", "1e2", "2147483648", "NaN", ""] {
            assert!(parse(&json!({"page":bad})).is_err());
        }
    }
}
