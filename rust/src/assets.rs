//! Multipart policy. Only metadata and at most twelve signature bytes cross
//! the JSON boundary. Never copy an image into the UI or Wasm response.
use crate::Reply;
use serde_json::{Value, json};

fn reject(message: &str) -> Value {
    json!({"error":message})
}
pub fn kind(bytes: &Value) -> &'static str {
    let mut data = [0; 12];
    let mut n = 0;
    for item in bytes.as_array().into_iter().flatten().take(12) {
        let Some(byte) = item.as_u64().and_then(|v| u8::try_from(v).ok()) else {
            return "";
        };
        data[n] = byte;
        n += 1
    }
    let data = &data[..n];
    if data.starts_with(&[255, 216, 255]) {
        "jpeg"
    } else if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        "gif"
    } else if n == 12 && data.starts_with(b"RIFF") && data.ends_with(b"WEBP") {
        "webp"
    } else {
        ""
    }
}
pub fn policy(input: &Value) -> Reply {
    let name = input["target"].as_str().unwrap_or_default();
    let (role, denied, folder) = match name {
        "markdown" => (
            "admin",
            "无权限，请先登录管理员账号",
            "arc-portfolio/md-attachments",
        ),
        "gallery" => ("admin", "Unauthorized", "arc-portfolio/gallery"),
        "cursor" => ("admin", "Unauthorized", "arc-portfolio/cursor-effects"),
        "post" => (
            "admin",
            "无权限，请重新登录后再试",
            "arc-portfolio/post-images",
        ),
        "project" => ("admin", "无权限", "arc-portfolio/projects"),
        "slide" => ("admin", "无权限", "arc-portfolio/slides"),
        "avatar" => ("account", "未登录", "avatars"),
        "submission" => ("account", "请先登录", "arc-portfolio/user-uploads"),
        _ => return Err("上传目标无效"),
    };
    Ok(json!({"role":role,"denied":denied,"folder":folder,
        "failure":if matches!(name,"avatar"|"post"|"markdown"){"上传失败，请重试"}else{"上传失败"}}))
}

pub fn upload(d: &Value) -> Reply {
    let policy = policy(d)?;
    let target = d["target"].as_str().unwrap_or_default();
    if target == "markdown" {
        return Ok(markdown(d));
    }
    let avatar = target == "avatar";
    let cursor = target == "cursor";
    let Some(size) = d["size"].as_u64() else {
        return Ok(reject(if avatar {
            "未找到文件"
        } else {
            "请选择文件"
        }));
    };
    let mime = d["mime"].as_str().unwrap_or_default();
    let key = d["key"].as_str().unwrap_or_default().trim().to_lowercase();
    if cursor {
        if key.is_empty() {
            return Ok(reject("请输入 key"));
        }
        if key.len() > 100
            || !key
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Ok(reject("key 只能包含小写字母、数字、连字符"));
        }
    }
    let (mb, limit) = match target {
        "cursor" => (8, "文件超过 8MB 限制"),
        "avatar" => (5, "图片不能超过 5MB"),
        _ => (10, "图片不能超过 10MB"),
    };
    if size > (mb * 1024 * 1024) {
        return Ok(reject(limit));
    }
    let common = matches!(mime, "image/jpeg" | "image/png" | "image/webp");
    if avatar && !common {
        return Ok(reject("只支持 JPG/PNG/WebP"));
    }
    if matches!(target, "post" | "submission") && !common && mime != "image/gif" {
        return Ok(reject("仅支持 JPG/PNG/WebP/GIF"));
    }
    if cursor
        && mime != "image/gif"
        && !d["name"]
            .as_str()
            .is_some_and(|v| v.to_ascii_lowercase().ends_with(".gif"))
    {
        return Ok(reject("仅支持 .gif 文件"));
    }
    let format = kind(&d["signature"]);
    if cursor && format != "gif" {
        return Ok(reject("文件不是 GIF 图片"));
    }
    if avatar && matches!(format, "" | "gif") {
        return Ok(reject("文件不是支持的 JPG/PNG/WebP 图片"));
    }
    if format.is_empty() {
        return Ok(reject("文件不是支持的 JPG/PNG/WebP/GIF 图片"));
    }
    let mut options = json!({"folder":policy["folder"],"resource_type":"image"});
    let mut plan = json!({});
    let nonce = d["nonce"].as_str().unwrap_or_default();
    match target {
        "avatar" => {
            let uid = d["actor"].as_u64().filter(|n| *n > 0).ok_or("账号无效")?;
            options["public_id"] = json!(format!("user_{uid}_{nonce}"));
            options["overwrite"] = json!(false);
            options["transformation"] =
                json!([{"width":200,"height":200,"crop":"fill","gravity":"face"}])
        }
        "cursor" => {
            options["public_id"] = json!(format!("{key}_{nonce}"));
            options["overwrite"] = json!(false);
            plan["filename"] = json!(format!("{key}.gif"))
        }
        "gallery" => {
            let tags = d["tags"]
                .as_str()
                .unwrap_or_default()
                .split(|c: char| c.is_whitespace() || matches!(c, ',' | '，' | '\u{feff}'))
                .filter(|s| !s.is_empty())
                .take(10)
                .collect::<Vec<_>>();
            plan["tags"] = json!(tags)
        }
        _ => {}
    }
    plan["options"] = options;
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signatures_and_constraints() {
        assert_eq!(kind(&json!(b"RIFF1234WEBP")), "webp");
        assert_eq!(kind(&json!(b"RIFF1234WEB")), "");
        assert_eq!(kind(&json!([255, 216, 255])), "jpeg");
        let mut data =
            json!({"target":"avatar","signature":b"GIF89a","mime":"image/png","size":6,"actor":2});
        assert!(upload(&data).unwrap().get("error").is_some());
        data["target"] = json!("gallery");
        data["tags"] = json!("  风景，摄影,hello  world");
        assert_eq!(
            upload(&data).unwrap()["tags"],
            json!(["风景", "摄影", "hello", "world"])
        );
        data["size"] = json!(10485761);
        assert!(upload(&data).unwrap().get("error").is_some());
        data["target"] = json!("other");
        assert!(upload(&data).is_err());
    }
}

fn markdown(d: &Value) -> Value {
    let Some(size) = d["size"].as_u64() else {
        return reject("请选择 md 文件");
    };
    if size > 10 * 1024 * 1024 {
        return reject("文件不能超过 10MB");
    }
    let raw = d["name"].as_str().unwrap_or_default();
    let has_suffix = raw.to_ascii_lowercase().ends_with(".md");
    if !has_suffix
        && !matches!(
            d["mime"].as_str(),
            Some("text/markdown" | "text/plain" | "application/octet-stream")
        )
    {
        return reject("仅支持 Markdown（.md）文件");
    }
    let stem = if has_suffix {
        &raw[..raw.len() - 3]
    } else {
        raw
    };
    let mut name = String::new();
    for c in stem.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            name.push(c)
        } else if !name.ends_with('-') {
            name.push('-')
        }
        if name.len() == 40 {
            break;
        }
    }
    if name.is_empty() {
        name.push_str("file")
    }
    let nonce = d["nonce"].as_str().unwrap_or_default();
    json!({"options":{"folder":"arc-portfolio/md-attachments","resource_type":"raw","public_id":format!("arc-portfolio/md-attachments/{name}-{nonce}.md")}})
}

pub fn pet(d: &Value) -> Reply {
    if d.get("cell").is_some() {
        let parts = d["cell"].as_str().and_then(|s| s.split_once('x'));
        let digits = |v: &str| !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit());
        let Some((w, h)) = parts.filter(|(w, h)| digits(w) && digits(h)) else {
            return Ok(json!({"fw":192,"fh":208}));
        };
        let dim = |v: &str| {
            v.parse::<u32>()
                .ok()
                .filter(|n| (1..=2048).contains(n))
                .ok_or("Pet cell size invalid")
        };
        return Ok(json!({"fw":dim(w)?,"fh":dim(h)?}));
    }
    if d["badUrl"] == true
        || !d["price"].is_null() && d["price"].as_u64().is_none_or(|n| n > 2147483647)
    {
        return Ok(reject("输入或价格格式无效"));
    }
    if d["key"].is_null() || d["key"] == "" {
        return Ok(reject(
            "无法从输入中解析宠物 key，请粘贴 codex-pets.net 链接或直接输入 key",
        ));
    }
    let key = d["key"].as_str().unwrap_or_default();
    if !(1..=100).contains(&key.len())
        || !key
            .bytes()
            .enumerate()
            .all(|(i, b)| b.is_ascii_alphanumeric() || (i > 0 && matches!(b, b'_' | b'-')))
    {
        return Ok(reject("宠物 key 无效"));
    }
    let rarity = d["rarity"]
        .as_str()
        .filter(|s| matches!(*s, "common" | "rare" | "epic" | "legendary"))
        .unwrap_or("common");
    Ok(json!({"key":key,"rarity":rarity,"price":d["price"].as_u64().unwrap_or(300)}))
}
pub fn browse(d: &Value) -> Reply {
    let mut pets = vec![];
    let list = d["pets"].as_array().or_else(|| d["data"].as_array());
    for p in list.into_iter().flatten() {
        let string = |key: &str| p[key].as_str().unwrap_or_default();
        let name = if !string("displayName").is_empty() {
            &p["displayName"]
        } else if !string("name").is_empty() {
            &p["name"]
        } else {
            &p["id"]
        };
        let mut row = json!({
            "displayName":name,"description":String::from_utf16_lossy(&string("description").encode_utf16().take(150).collect::<Vec<_>>()),
            "kind":string("kind"),"tags":p["tags"].as_array().into_iter().flatten().take(5).collect::<Vec<_>>(),
            "viewCount":p["viewCount"].as_u64().unwrap_or(0),"likeCount":p["likeCount"].as_u64().unwrap_or(0),
            "hasSpritesheet":!string("spritesheetUrl").is_empty(),"hasPoster":!string("posterUrl").is_empty(),
            "ownerHandle":string("ownerHandle"),"ownerName":string("ownerName"),"ownerAvatarUrl":p["ownerAvatarUrl"]
        });
        for key in ["id", "spritesheetUrl", "posterUrl", "previewUrl"] {
            if let Some(v) = p.get(key) {
                row[key] = v.clone()
            }
        }
        if let Some(v) = p["validationReport"].get("cellSize") {
            row["cellSize"] = v.clone()
        }
        pets.push(row)
    }
    Ok(
        json!({"pets":pets,"total":d["total"].as_u64().unwrap_or(pets.len() as u64),"totalPages":d["totalPages"].as_u64().unwrap_or(1)}),
    )
}
