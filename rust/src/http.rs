use crate::{Reply, desk, server};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Headers<'a> {
    source: Option<&'a str>,
    target: Option<&'a str>,
    site: Option<&'a str>,
    length: Option<&'a str>,
    cookie: bool,
    limit: u64,
    enforce: bool,
}

// URL normalization stays with the host's WHATWG URL parser. No cookie value,
// access token, file or request body crosses the Wasm boundary for this check.
pub fn guard(data: &Value) -> Reply {
    let input = Headers::deserialize(data).map_err(|_| "请求来源无效")?;
    if input.enforce
        && (input.target.is_none()
            || input.site == Some("cross-site")
            || input.source.is_some_and(|s| Some(s) != input.target)
            || (input.cookie && input.source.is_none() && input.site != Some("same-origin")))
    {
        return Ok(json!([403, "跨站写入请求被拒绝"]));
    }
    if input.length.is_some_and(|s| {
        !s.bytes().all(|b| b.is_ascii_digit()) || !s.parse::<u64>().is_ok_and(|v| v <= input.limit)
    }) {
        return Ok(json!([413, "请求体过大或长度无效"]));
    }
    Ok(Value::Null)
}

pub fn read(input: &Value) -> Reply {
    let view = input["view"].as_str();
    if !matches!(view, Some("home" | "bank"))
        && !(view == Some("note") && input["note"].as_str().is_some_and(desk::uuid))
    {
        return Ok(Value::Null);
    }
    let revision = input["revision"]
        .as_u64()
        .filter(|&n| n <= 2147483647)
        .unwrap_or_default();
    Ok(
        json!({"owner":input["owner"].as_u64(),"view":view,"revision":revision,
        "note":input["note"].as_str(),"versions":server::manifest(&input["known"])?}),
    )
}

pub fn sync(input: &Value) -> Reply {
    let item = &input["body"];
    let Some(owner) = input["owner"]
        .as_u64()
        .filter(|&id| id > 0 && item["owner"].as_u64() == Some(id))
    else {
        return Ok(json!({"type":"denied"}));
    };
    let valid = |v: &Value| v.as_str().is_some_and(desk::uuid);
    let optional = |key: &str| item.get(key).is_some_and(|v| v.is_null() || valid(v));
    Ok(match item["type"].as_str() {
        Some("history") => json!({"owner":owner,"type":"history"}),
        Some("questions")
            if item["ids"]
                .as_array()
                .is_some_and(|ids| ids.len() <= 50 && ids.iter().all(valid)) =>
        {
            json!({"owner":owner,"type":"questions","ids":item["ids"]})
        }
        Some("link") if valid(&item["question"]) && optional("note") && optional("previous") => {
            json!({"owner":owner,"type":"link","question":item["question"],"note":item["note"],"previous":item["previous"]})
        }
        Some("sync") if desk::valid_batch(item) => {
            let write = item["grades"].as_array().is_some_and(|g| !g.is_empty())
                || item["links"].as_object().is_some_and(|l| !l.is_empty());
            json!({"owner":owner,"type":"sync","write":write,"grades":item["grades"],"links":item["links"]})
        }
        _ => json!({"type":"invalid"}),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn owner_is_not_chosen_by_the_browser() {
        let body = json!({"owner":4,"type":"history"});
        for other in [0, 3, 5] {
            assert_eq!(
                sync(&json!({"owner":other,"body":body})).unwrap()["type"],
                "denied"
            )
        }
        assert_eq!(
            sync(&json!({"owner":4,"body":body})).unwrap()["type"],
            "history"
        )
    }
    #[test]
    fn link_requires_explicit_previous_version() {
        let mut data = json!({"owner":4,"body":{"owner":4,"type":"link","question":"ab000000-0000-4000-8000-000000000001","note":null}});
        assert_eq!(sync(&data).unwrap()["type"], "invalid");
        data["body"]["previous"] = Value::Null;
        assert_eq!(sync(&data).unwrap()["type"], "link");
    }
    #[test]
    fn write_policy() {
        let mut req = json!({"enforce":true,"limit":40,"target":"https://a.test","cookie":true});
        assert_eq!(guard(&req).unwrap()[0], 403);
        req["site"] = "same-origin".into();
        assert_eq!(guard(&req).unwrap(), Value::Null);
        for len in [
            "",
            "-1",
            "+3",
            "0x3",
            "41",
            "99999999999999999999999999999999999",
        ] {
            req["length"] = len.into();
            assert_eq!(guard(&req).unwrap()[0], 413);
        }
    }
}
