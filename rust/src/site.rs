//! Field boundaries for public and account requests.
use crate::{Reply, desk::uuid, notebook::trim};
use serde_json::{Value, json};

fn fail(message: &str) -> Value {
    json!({"error":message})
}
pub fn profile(input: &Value) -> Reply {
    let b = &input["body"];
    let mut clean = json!({});
    for field in [
        "name",
        "phone",
        "bio",
        "location",
        "motto",
        "title",
        "website",
        "github_url",
        "twitter_url",
    ] {
        if !b[field].is_null() && !b[field].is_string() {
            return Ok(fail(
                if matches!(field, "website" | "github_url" | "twitter_url") {
                    "个人链接需使用安全的 HTTP/HTTPS 地址"
                } else {
                    "资料字段格式无效"
                },
            ));
        }
        clean[field] = json!(b[field].as_str().map(trim));
    }
    if let Some(tech) = b.get("tech_stack")
        && tech.as_array().is_none_or(|a| {
            a.iter()
                .any(|item| item.as_str().is_none_or(|s| s.encode_utf16().count() > 100))
        })
    {
        return Ok(fail("技术栈格式无效"));
    }
    if input["unsafeLink"] == true {
        return Ok(fail("个人链接需使用安全的 HTTP/HTTPS 地址"));
    }
    if !b["avatar"].is_null() && (!b["avatar"].is_string() || input["unsafeAvatar"] == true) {
        return Ok(fail("头像地址无效"));
    }
    let name = clean["name"].as_str().unwrap_or_default();
    if name.is_empty() {
        return Ok(fail("昵称不能为空"));
    }
    if name.encode_utf16().count() > 30 {
        return Ok(fail("昵称不能超过 30 字"));
    }
    for (field, max, msg) in [
        ("phone", 20, "手机号格式有误"),
        ("bio", 200, "简介不能超过 200 字"),
        ("location", 100, "所在地不能超过 100 字"),
        ("motto", 100, "签名不能超过 100 字"),
        ("title", 100, "职位不能超过 100 字"),
    ] {
        if b[field]
            .as_str()
            .is_some_and(|s| s.encode_utf16().count() > max)
        {
            return Ok(fail(msg));
        }
    }
    let stack = b["tech_stack"].as_array().cloned().unwrap_or_default();
    if stack.len() > 30 {
        return Ok(fail("技术栈最多 30 项"));
    }
    clean["tech_stack"] = json!(stack);
    clean["avatar"] = b["avatar"].clone();
    Ok(clean)
}

pub fn contact(d: &Value) -> Reply {
    let name = d["name"].as_str().map(trim).unwrap_or_default();
    let message = d["message"].as_str().map(trim).unwrap_or_default();
    if !(1..=60).contains(&name.encode_utf16().count())
        || !(1..=10000).contains(&message.encode_utf16().count())
        || d["email"].as_str().is_none_or(str::is_empty)
    {
        return Ok(Value::Null);
    }
    Ok(json!({"name":name,"email":d["email"],"message":message}))
}

pub fn download(d: &Value) -> Reply {
    if d["missing"] == true {
        return Ok(json!({"status":400,"error":"缺少 url 参数"}));
    }
    if d["trusted"] != true {
        return Ok(json!({"status":403,"error":"只允许本站可信 HTTPS 附件"}));
    }
    let raw = d["filename"].as_str().unwrap_or("attachment");
    let clean = String::from_utf16_lossy(&raw.encode_utf16().take(180).collect::<Vec<_>>())
        .replace(['\r', '\n'], "");
    let filename = if trim(&clean).is_empty() {
        "attachment"
    } else {
        trim(&clean)
    };
    let lower = filename.to_ascii_lowercase();
    let mime = if lower.ends_with(".md") {
        "text/markdown; charset=utf-8"
    } else if lower.ends_with(".pdf") {
        "application/pdf"
    } else {
        "application/octet-stream"
    };
    Ok(json!({"filename":filename,"mime":mime}))
}

pub fn visit(d: &Value) -> Reply {
    let v4 = |key: &str| {
        d[key].as_str().is_some_and(|s| {
            uuid(s)
                && s.as_bytes()[14] == b'4'
                && matches!(s.as_bytes()[19], b'8' | b'9' | b'a' | b'b' | b'A' | b'B')
        })
    };
    if !v4("visitorId") || !v4("sessionId") {
        return Ok(Value::Null);
    }
    let path = d["path"].as_str().unwrap_or_default();
    if !path.starts_with('/')
        || path.starts_with("//")
        || matches!(
            path.split('/')
                .nth(1)
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str(),
            "api"
                | "admin"
                | "dashboard"
                | "profile"
                | "login"
                | "register"
                | "forgot-password"
                | "reset-password"
        )
    {
        return Ok(Value::Null);
    }
    Ok(
        json!({"path":path.chars().take(500).collect::<String>(),"visitorId":d["visitorId"],"sessionId":d["sessionId"]}),
    )
}

pub fn reports(input: &Value) -> Reply {
    let mut result = vec![];
    let rows = input
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_else(|| std::slice::from_ref(input));
    for row in rows.iter().take(10) {
        let report = if row["csp-report"].is_null() {
            &row["body"]
        } else {
            &row["csp-report"]
        };
        let choose = |a: &str, b: &str| {
            if report[a].is_null() {
                report[b].as_str()
            } else {
                report[a].as_str()
            }
        };
        let Some(directive) = choose("effective-directive", "effectiveDirective") else {
            continue;
        };
        if !matches!(
            directive,
            "script-src"
                | "script-src-elem"
                | "script-src-attr"
                | "style-src"
                | "style-src-elem"
                | "style-src-attr"
                | "img-src"
                | "connect-src"
                | "font-src"
                | "media-src"
                | "frame-src"
                | "object-src"
                | "base-uri"
                | "form-action"
        ) {
            continue;
        }
        let blocked = choose("blocked-uri", "blockedURL").unwrap_or_default();
        let scheme = match blocked {
            "inline" | "eval" => blocked,
            _ => match blocked.split_once(':') {
                Some((s @ ("http" | "https" | "data" | "blob"), _)) => s,
                _ => "other",
            },
        };
        result.push(json!({"directive":directive,"scheme":scheme}))
    }
    Ok(Value::Array(result))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_only_returns_editable_fields() {
        let v =
            profile(&json!({"body":{"name":" Name ","id":5,"role":"admin","points":99}})).unwrap();
        assert_eq!(v["name"], "Name");
        for key in ["id", "points", "role"] {
            assert!(v.get(key).is_none())
        }
        assert!(
            profile(&json!({"body":{"name":"Name"},"unsafeLink":true})).unwrap()["error"]
                .is_string()
        );
    }
    #[test]
    fn reports_never_include_urls() {
        let raw = json!({"body":{"effectiveDirective":"img-src","blockedURL":"https://example.invalid/private"}});
        assert_eq!(
            reports(&raw).unwrap(),
            json!([{"directive":"img-src","scheme":"https"}])
        );
        assert_eq!(
            reports(&json!(vec![raw; 12]))
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            10
        );
    }
    #[test]
    fn restrict_filename_and_paths() {
        assert_eq!(
            download(&json!({"trusted":true,"filename":" \r\nx.PDF "})).unwrap(),
            json!({"filename":"x.PDF","mime":"application/pdf"})
        );
        let id = "abcdaaaa-1234-4123-8111-abbaabbaabba";
        assert_eq!(
            visit(&json!({"visitorId":id,"sessionId":id,"path":"/Profile/9"})).unwrap(),
            Value::Null
        );
    }
}

pub fn research(d: &Value) -> Reply {
    if d["authenticated"] != true {
        return Ok(json!({"status":401,"body":{"error":"未登录"}}));
    }
    let url = d["urls"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .find(|s| !s.is_empty())
        .unwrap_or("ws://localhost:8000");
    Ok(json!({"status":200,"body":{"url":url}}))
}
