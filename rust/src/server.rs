use crate::Reply;
use serde_json::{Value, json};

pub fn manifest(data: &Value) -> Reply {
    if data.as_object().is_some_and(|map| {
        map.len() <= 5000
            && map.iter().all(|(key, rev)| {
                key.encode_utf16().count() <= 128
                    && rev
                        .as_u64()
                        .is_some_and(|n| (1..=9007199254740991).contains(&n))
            })
    }) {
        Ok(data.clone())
    } else {
        Ok(json!({}))
    }
}

pub fn search_plan(query: &Value) -> Reply {
    let q = query["q"].as_str().ok_or("关键词格式错误")?;
    let page = query["page"]
        .as_u64()
        .filter(|p| (1..=2147483647).contains(p))
        .ok_or("页码无效")?;
    let size = query["pageSize"]
        .as_u64()
        .filter(|p| (1..=50).contains(p))
        .ok_or("每页数量无效")?;
    let mut literal = String::new();
    for c in q.chars() {
        if matches!(c, '\\' | '%' | '_') {
            literal.push('\\')
        }
        literal.push(c)
    }
    Ok(json!({"term":format!("%{literal}%"),"prefix":format!("{literal}%"),"offset":(page-1)*size}))
}

pub fn search_result(input: &Value) -> Reply {
    let query = &input["query"];
    let size = query["pageSize"]
        .as_u64()
        .filter(|&n| n != 0)
        .ok_or("每页数量无效")?;
    let kind = query["type"].as_str().ok_or("无效的搜索分类")?;
    let mut counts = json!({});
    for k in ["all", "post", "skill", "gallery"] {
        counts[k] = input["counts"][k].as_u64().unwrap_or_default().into();
    }
    let total = counts[kind].as_u64().ok_or("无效的搜索分类")?;
    Ok(json!({"counts":counts,"total":total,"totalPages":total.div_ceil(size)}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_escapes_like_metacharacters() {
        let query = json!({"q":"%_\\","page":2147483647u32,"pageSize":50,"type":"post"});
        assert_eq!(
            search_plan(&query).unwrap(),
            json!({"term":"%\\%\\_\\\\%","prefix":"\\%\\_\\\\%","offset":107374182300u64})
        );
        assert_eq!(
            search_result(&json!({"query":query,"counts":{"post":51}})).unwrap()["totalPages"],
            2
        );
    }
}
