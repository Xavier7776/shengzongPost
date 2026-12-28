use crate::{Reply, desk::view};
use serde_json::{Value, json};

pub fn navigation(state: &Value) -> Reply {
    let admin = state["admin"] == true;
    let path = state["path"].as_str().unwrap_or_default();
    let mut items = Vec::new();
    for (label, href) in [
        ("首页", "/"),
        ("博客", "/blog"),
        if admin {
            ("学习", "/study")
        } else {
            ("笔记", "/notes")
        },
        ("热门", "/skills"),
        ("个人项目", "/work"),
        ("关于", "/projects"),
    ] {
        let active = path == href
            || path
                .strip_prefix(href)
                .is_some_and(|rest| rest.starts_with('/'));
        items.push(json!({"label":label,"href":href,"active":active}));
    }
    Ok(Value::Array(items))
}

pub fn desk_tabs(state: &Value) -> Reply {
    let current = view(state["current"].as_str().unwrap_or_default());
    let bank = |name: &str| matches!(name, "bank" | "practice" | "mistakes");
    let last = state["last"].as_str().filter(|s| bank(s)).unwrap_or("bank");
    let mut items = Vec::new();
    for (key, label, destination) in [
        ("home", "今日任务", "home"),
        ("notes", "笔记", "notes"),
        ("practice", "刷题", last),
    ] {
        let active = if key == "practice" {
            bank(current)
        } else {
            key == current
        };
        items.push(json!({"key":key,"label":label,"active":active,"destination":destination}));
    }
    Ok(Value::Array(items))
}

pub fn history(state: &Value) -> Reply {
    let remove = state["remove"].as_str();
    let add = state["add"].as_str().filter(|s| !s.is_empty());
    let mut items: Vec<&str> = add.into_iter().collect();
    for value in state["items"].as_array().into_iter().flatten() {
        if let Some(s) = value.as_str() {
            if s.encode_utf16().count() <= 120 && Some(s) != remove && Some(s) != add {
                items.push(s)
            }
            if items.len() >= 10 {
                break;
            }
        }
    }
    Ok(json!(items))
}

pub fn search_tabs(counts: &Value) -> Reply {
    Ok(Value::Array([("all","全部"),("post","博客"),("skill","Skills"),("gallery","画廊")].into_iter()
       .map(|(key,label)|json!({"key":key,"label":label,"count":counts[key].as_u64().unwrap_or_default()})).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn navigation_respects_account_and_path_boundaries() {
        assert_eq!(
            navigation(&json!({"path":"/blog/a"})).unwrap()[1]["active"],
            true
        );
        assert_eq!(
            navigation(&json!({"path":"/blogger"})).unwrap()[1]["active"],
            false
        );
        assert_eq!(navigation(&json!({})).unwrap()[2]["href"], "/notes");
        assert_eq!(
            navigation(&json!({"admin":true})).unwrap()[2]["href"],
            "/study"
        );
        assert_eq!(
            desk_tabs(&json!({"current":"mistakes","last":"mistakes"})).unwrap()[2]["destination"],
            "mistakes"
        );
        assert_eq!(
            history(&json!({"add":"rust","items":["a","rust",null]})).unwrap(),
            json!(["rust", "a"])
        );
    }
}
