//! Pure HTTP handlers. The host supplies the verified actor separately from
//! untrusted request data, then executes only the operations bound to that route.
use crate::Reply;
use serde_json::{Value, json};
mod account;
mod admin;
mod catalog;
mod content;
mod publication;
mod workspace;
fn workspace_op(op: &str) -> bool {
    op.starts_with("study.") || op.starts_with("workbook.")
}

const COST: i64 = 2000;
fn error(status: u16, msg: &str) -> Value {
    json!({"status":status,"body":{"error":msg}})
}
fn response(body: Value) -> Value {
    json!({"status":200,"body":body})
}
fn private(body: Value) -> Value {
    json!({"status":200,"body":body,"cache":"no-store"})
}
fn call(name: &str, args: Value) -> Value {
    json!({"calls":[[name,args]]})
}
fn pass(name: &str, args: Value) -> Value {
    json!({"calls":[[name,args]],"passthrough":true})
}
fn nonempty(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty())
}
fn positive(v: &Value) -> Option<u64> {
    let n = if let Some(s) = v.as_str() {
        s.trim().parse::<u64>().ok()?
    } else {
        v.as_u64()?
    };
    (1..=9007199254740991).contains(&n).then_some(n)
}

pub fn access(data: &Value) -> Reply {
    let op = data["op"].as_str().ok_or("无效路由")?;
    Ok(json!(match op {
        "posts.list" | "user.posts" | "user.likes" | "skills.list" | "skills.detail"
        | "trending" => "public",
        "points" if nonempty(&data["query"]["userId"]).is_some() => "public",
        "images.list" | "images.delete" | "comments.all" | "edits.all" | "comment.review"
        | "comment.delete" | "edit.review" | "edit.admin" | "article.create" | "article.patch"
        | "article.delete" | "article.batch" => "admin",
        "comment.list" => "optional",
        "newsletter" | "gallery.like" => "public",
        "content.gallery" => "public",
        "content.projects" | "content.slides" if data["query"]["admin"] != "1" => "public",
        name if name.starts_with("admin.") || name.starts_with("content.") => "admin",
        "frames.list" | "cursors.list" | "reaction.get" | "post.view" | "follow.get" => "optional",
        name if name.starts_with("study.") => "study",
        _ => "account",
    }))
}

pub fn begin(data: &Value) -> Reply {
    let op = data["op"].as_str().ok_or("无效路由")?;
    let uid = positive(&data["actor"]);
    if workspace_op(op) {
        return Ok(workspace::begin(op, uid, data));
    }
    let access = access(data)?;
    if access == "admin" && data["admin"] != true {
        if op == "article.batch" {
            return Ok(error(403, "无管理员权限"));
        }
        return Ok(error(
            401,
            match op {
                "admin.stats" => "未授权",
                "images.list" | "images.delete" | "comments.all" | "edits.all" | "edit.admin"
                | "edit.review" | "comment.review" | "comment.delete" => "无权限",
                name if name.starts_with("content.projects")
                    || name.starts_with("content.slides") =>
                {
                    "无权限"
                }
                _ => "Unauthorized",
            },
        ));
    }
    if access == "account" && uid.is_none() {
        if !data["actor"].is_null() {
            if op == "article.read" {
                return Ok(error(401, "无效的用户身份"));
            }
            return Ok(error(400, "用户信息异常"));
        }
        let msg = if op.starts_with("research.") || op == "points" {
            "未登录"
        } else {
            "请先登录"
        };
        return Ok(error(401, msg));
    }
    if publication::handles(op) {
        return Ok(publication::begin(op, data, uid));
    }
    if data.get("body").is_none() {
        match op {
            "research.charge" => return Ok(json!({"read":"optional-charge"})),
            "frames.buy" | "cursors.buy" | "frames.equip" | "cursors.equip"
            | "notifications.read" | "bookmark.toggle" | "reaction.toggle" | "post.view"
            | "follow.toggle" | "research.create" | "newsletter" => {
                return Ok(json!({"read":"json"}));
            }
            _ => {}
        }
    }
    Ok(match op {
        name if name.starts_with("admin.") => admin::begin(op, data),
        name if name.starts_with("content.") => content::begin(op, data),
        "gallery.like" => match positive(&data["params"]["id"]) {
            Some(id) => json!({"quota":"gallery-like","calls":[["likeGalleryImage",[id]]]}),
            None => error(400, "无效 ID"),
        },
        "newsletter" => {
            let email = data["body"]["email"]
                .as_str()
                .unwrap_or_default()
                .trim()
                .to_lowercase();
            let valid = email.encode_utf16().count() <= 254
                && !email.chars().any(|c| c.is_whitespace() || c == '\u{feff}')
                && email.split_once('@').is_some_and(|(user, host)| {
                    !user.is_empty()
                        && !host.contains('@')
                        && host.split_once('.').is_some_and(|(domain, tail)| {
                            !domain.is_empty() && tail.encode_utf16().count() >= 2
                        })
                });
            if !valid {
                error(400, "请输入有效的邮箱地址")
            } else {
                json!({"quota":"newsletter","key":email,"calls":[["subscribeNewsletter",[email]]]})
            }
        }
        "images.list" => pass(
            "getPostImages",
            data["query"]["slug"]
                .as_str()
                .map_or(json!([]), |s| json!([s])),
        ),
        "images.delete" => match positive(&data["query"]["id"]) {
            Some(id) => json!({"calls":[["deletePostImage",[id]]],"asset":"optional"}),
            None => error(400, "缺少 id"),
        },
        "comments.all" => pass("getAllCommentsAdmin", json!([])),
        "edits.all" => pass("getAllEditRequests", json!([])),
        "posts.list" | "user.posts" | "user.likes" | "skills.list" | "skills.detail"
        | "trending" => catalog::begin(op, data),
        _ => account::begin(op, data, uid),
    })
}

pub fn finish(data: &Value) -> Reply {
    let op = data["op"].as_str().ok_or("无效路由")?;
    let values = &data["values"];
    let first = &values[0];
    let context = &data["context"];
    if publication::handles(op) {
        return Ok(publication::finish(op, first, context));
    }
    Ok(match op {
        "posts.list" | "skills.list" | "skills.detail" | "trending" => {
            catalog::finish(op, values, context)
        }
        "frames.list" | "cursors.list" => {
            let (items, equipped) = if op == "frames.list" {
                ("frames", "equippedFrameId")
            } else {
                ("effects", "equippedEffectId")
            };
            private(
                json!({(items):first,"purchased":values.get(1).cloned().unwrap_or(json!([])),(equipped):values[2]["id"],"points":values[3].as_u64().unwrap_or(0)}),
            )
        }
        "frames.buy" | "cursors.buy" => {
            let mut body = first.clone();
            body["ok"] = true.into();
            response(body)
        }
        "frames.equip" => response(json!({"ok":true,"equippedFrameId":context})),
        "cursors.equip" => response(json!({"ok":true,"equippedEffectId":context})),
        "notifications.list" => response(
            json!({"notifications":first,"page":context["page"],"pageSize":context["pageSize"]}),
        ),
        "notifications.read" | "notifications.all" => response(json!({"ok":true,"updated":first})),
        "images.delete" if first.is_null() => error(404, "记录不存在"),
        "images.delete" => response(json!({"ok":true})),
        "notifications.count" => response(json!({"count":first})),
        "points" if values.get(1).is_some() => private(json!({"points":first,"history":values[1]})),
        "points" => private(json!({"points":first})),
        "bookmark.get" | "bookmark.toggle" => response(json!({"bookmarked":first})),
        "reaction.toggle" => response(values[1].clone()),
        "post.view" => response(
            json!({"ok":true,"pointsAdded":values.get(1).cloned().unwrap_or(json!(false))}),
        ),
        "follow.get" | "follow.toggle" => {
            let mut body = json!({"isFollowing":false,"isMutual":false});
            for item in values.as_array().into_iter().flatten() {
                if let Some(map) = item.as_object() {
                    for (key, val) in map {
                        body[key] = val.clone()
                    }
                }
            }
            response(body)
        }
        "research.points" => {
            private(json!({"points":first,"cost":COST,"canUse":first.as_i64().unwrap_or(0)>=COST}))
        }
        "research.charge" if first["paid"] == true => private(
            json!({"success":true,"remaining":first["remaining"],"cost":COST,"refSlug":first["refSlug"]}),
        ),
        "research.charge" => {
            let current = first["remaining"].as_i64().unwrap_or(0);
            json!({"status":402,"body":{"error":"积分不足","current":current,"needed":COST,"shortage":COST-current}})
        }
        "research.list" => private(json!({"reports":first})),
        "research.create" => private(json!({"success":true,"report":first})),
        "research.detail" if first.is_null() => error(404, "研报不存在"),
        "research.detail" => private(json!({"report":first})),
        "research.delete" => response(json!({"success":true})),
        name if name.starts_with("admin.") => admin::finish(op, values, context),
        name if name.starts_with("content.") => content::finish(op, first),
        name if workspace_op(name) => workspace::finish(name, first, context),
        "newsletter" => response(
            json!({"ok":true,"message":if first["alreadySubscribed"]==true{"这个邮箱已经订阅过啦"}else{"订阅成功，感谢关注！"}}),
        ),
        "gallery.like" => response(json!({"success":true,"likes":first})),
        _ => return Err("无效响应"),
    })
}

pub fn failure(data: &Value) -> Reply {
    let op = data["op"].as_str().unwrap_or_default();
    let cause = data["cause"].as_str().unwrap_or_default();
    if publication::handles(op) {
        return Ok(publication::failure(op, cause, data));
    }
    Ok(match op {
        "frames.buy" | "cursors.buy" | "frames.equip" | "cursors.equip" => error(
            400,
            match cause {
                "Frame not found"
                | "Cursor effect not found"
                | "Insufficient points"
                | "Frame not owned"
                | "Cursor effect not owned" => cause,
                _ if op.ends_with(".buy") => "购买失败",
                _ => "操作失败",
            },
        ),
        "reaction.toggle" | "bookmark.toggle" if cause == "Post not found" => {
            error(404, "文章不存在")
        }
        "research.charge" => error(500, "扣费失败，请稍后再试"),
        "research.create" => error(500, "保存失败"),
        "images.list" => error(500, "查询失败"),
        "images.delete" | "research.delete" => error(500, "删除失败"),
        "research.points" | "research.list" | "research.detail" | "points" | "user.posts"
        | "edits.all" => error(500, "查询失败"),
        "post.view" => error(500, "记录失败"),
        "notifications.read" | "notifications.all" | "bookmark.toggle" | "follow.toggle"
        | "reaction.toggle" => error(500, "操作失败"),
        name if name.starts_with("admin.") => admin::failure(op, cause),
        name if name.starts_with("content.") => content::failure(op, cause),
        name if workspace_op(name) => workspace::failure(name),
        "newsletter" => error(500, "订阅失败，请稍后再试"),
        "gallery.like" if cause == "Gallery image not found" => error(404, "图片不存在"),
        "gallery.like" => error(500, "点赞失败"),
        _ => error(500, "读取失败"),
    })
}
