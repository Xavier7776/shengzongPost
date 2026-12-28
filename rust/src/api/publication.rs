//! Article, submission and comment policy. Only session and database results
//! from the host can authorize reading drafts or changing ownership.
use super::{call, error, nonempty, pass, positive, response};
use serde_json::{Value, json};

pub fn handles(op: &str) -> bool {
    op.starts_with("article.") || op.starts_with("edit.") || op.starts_with("comment.")
}

fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}
fn filled(s: &Value) -> Option<&str> {
    s.as_str().map(trim).filter(|v| !v.is_empty())
}
fn field(s: &Value, max: usize) -> bool {
    filled(s).is_some() && s.as_str().unwrap_or_default().encode_utf16().count() <= max
}
fn article(b: &Value, slug: Option<&str>) -> Value {
    let mut record = json!({});
    for k in [
        "slug",
        "title",
        "excerpt",
        "content",
        "tags",
        "published",
        "cover_image",
        "attachments",
        "author_id",
    ] {
        if let Some(v) = b.get(k)
            && (k != "author_id" || !v.is_null())
        {
            record[k] = v.clone();
        }
    }
    if let Some(slug) = slug {
        let mut plan = call("updatePost", json!([slug, record]));
        plan["context"] = json!(slug);
        return plan;
    }
    if !field(&b["slug"], 160)
        || !field(&b["title"], 300)
        || filled(&b["content"]).is_none()
        || b.get("excerpt").is_some_and(|v| !v.is_string())
        || b.get("tags").is_some_and(|v| {
            v.as_array().is_none_or(|a| {
                a.len() > 30
                    || a.iter()
                        .any(|s| s.as_str().is_none_or(|t| t.encode_utf16().count() > 100))
            })
        })
    {
        return error(400, "slug、title、content 为必填项");
    }
    for (key, default) in [
        ("tags", json!([])),
        ("published", json!(false)),
        ("cover_image", Value::Null),
        ("attachments", json!([])),
    ] {
        if record[key].is_null() {
            record[key] = default
        }
    }
    call("create", json!([record]))
}

fn batch(b: &Value) -> Value {
    if !b.is_object() {
        return error(400, "参数错误");
    }
    let invalid = || error(400, "action 或 slugs 无效，单次最多 50 篇");
    let Some(action @ ("publish" | "unpublish" | "delete")) = b["action"].as_str() else {
        return invalid();
    };
    let Some(slugs) = b["slugs"]
        .as_array()
        .filter(|a| (1..=50).contains(&a.len()))
    else {
        return invalid();
    };
    let mut unique = vec![];
    for item in slugs {
        if !field(item, 160) {
            return invalid();
        }
        if !unique.contains(&item) {
            unique.push(item)
        }
    }
    call(action, json!([unique]))
}

fn submission(b: &Value, uid: Option<u64>) -> Value {
    let (Some(slug), Some(title), Some(content)) = (
        nonempty(&b["post_slug"]),
        filled(&b["title"]),
        filled(&b["content"]),
    ) else {
        return error(400, "slug、标题和正文不能为空");
    };
    let cover = &b["cover_image"];
    let from = &b["from_id"];
    if (!b["excerpt"].is_null() && !b["excerpt"].is_string())
        || (!b["tags"].is_null()
            && b["tags"]
                .as_array()
                .is_none_or(|a| a.iter().any(|t| !t.is_string())))
        || (!cover.is_null() && !cover.is_string())
        || (!from.is_null() && (!from.is_number() || positive(from).is_none()))
    {
        return error(400, "提交字段格式无效");
    }
    let record = json!({"post_slug":slug,"user_id":uid,"title":title,"content":content,
        "excerpt":b["excerpt"].as_str().map(trim).unwrap_or_default(),"tags":b["tags"].as_array().cloned().unwrap_or_default(),
        "cover_image":cover,"from_id":from});
    let mut plan = call("createEditRequest", json!([record]));
    plan["cover"] = cover.clone();
    plan
}

pub fn begin(op: &str, d: &Value, uid: Option<u64>) -> Value {
    let id = positive(&d["params"]["id"]);
    let slug = d["params"]["slug"].as_str().unwrap_or_default();
    let b = &d["body"];
    if matches!(
        op,
        "edit.mine" | "edit.admin" | "edit.review" | "comment.delete" | "comment.review"
    ) && id.is_none()
    {
        return error(400, "参数错误");
    }
    match op {
        "article.read" => {
            json!({"calls":[["getUserRoleById",[uid]]],"context":{"slug":slug,"actor":uid,"claimed":d["role"]=="admin"},"resolve":true})
        }
        "article.delete" => json!({"calls":[["deletePost",[slug]]],"context":slug}),
        "edit.list" => pass("getEditRequestsByUser", json!([uid])),
        "edit.mine" | "edit.admin" => json!({"calls":[["getEditRequestById",[id]]],"context":uid}),
        "comment.list" => match nonempty(&d["query"]["slug"]) {
            Some(slug) => pass("getApprovedComments", json!([slug, uid])),
            None => error(400, "缺少 slug"),
        },
        "comment.delete" => call("deleteComment", json!([id])),
        "comment.create" | "edit.create" if d.get("body").is_none() => {
            json!({"read":"json","quota":if op=="edit.create"{"submission"}else{"comment"}})
        }
        _ if d.get("body").is_none() => json!({"read":"json"}),
        "article.batch" => batch(b),
        "article.create" => article(b, None),
        "article.patch" => article(b, Some(slug)),
        "edit.create" => submission(b, uid),
        "edit.review" => {
            if !matches!(b["status"].as_str(), Some("approved" | "rejected")) {
                return error(400, "status 必须为 approved 或 rejected");
            }
            if !b["admin_note"].is_null() && !b["admin_note"].is_string() {
                return error(400, "审核备注必须为文字");
            }
            call(
                "reviewEditRequest",
                json!([id, b["status"], b["admin_note"]]),
            )
        }
        "comment.review" => match b["action"].as_str() {
            Some("approve") => pass("updateCommentStatus", json!([id, "approved"])),
            Some("reject") => pass("updateCommentStatus", json!([id, "rejected"])),
            _ => error(400, "非法操作"),
        },
        "comment.like" => match positive(&b["commentId"]) {
            Some(id) => pass("toggleCommentLike", json!([id, uid])),
            None => error(400, "缺少 commentId"),
        },
        "comment.create" => {
            let (Some(slug), Some(content)) = (nonempty(&b["post_slug"]), filled(&b["content"]))
            else {
                return error(400, "内容不能为空");
            };
            if content.encode_utf16().count() > 1000 {
                return error(400, "评论不能超过 1000 字");
            }
            call(
                "createComment",
                json!([{"post_slug":slug,"user_id":uid,"user_name":d["name"].as_str().unwrap_or("匿名用户"),
                "content":content,"parent_id":positive(&b["parent_id"])}]),
            )
        }
        _ => error(400, "无效操作"),
    }
}

fn published(post: &Value) -> Value {
    if post["published"] == true {
        json!([post["slug"]])
    } else {
        json!([])
    }
}

pub fn finish(op: &str, first: &Value, ctx: &Value) -> Value {
    match op {
        "article.read" if ctx.get("claimed").is_some() => {
            let admin = ctx["claimed"] == true && first == "admin";
            let name = if admin {
                "getPostBySlugAdmin"
            } else {
                "getPostBySlug"
            };
            json!({"calls":[[name,[ctx["slug"]]]],"context":{"admin":admin,"actor":ctx["actor"]}})
        }
        "article.read"
            if first.is_null() || (ctx["admin"] != true && first["author_id"] != ctx["actor"]) =>
        {
            error(404, "文章不存在")
        }
        "article.read" => json!({"status":200,"body":first,"cache":"private, no-store"}),
        "article.create" => json!({"status":201,"body":first,"invalidate":published(first)}),
        "article.patch" => json!({"status":200,"body":first,"invalidate":[ctx,first["slug"]]}),
        "article.delete" => json!({"status":200,"body":{"ok":true},"invalidate":[ctx]}),
        "article.batch" => {
            let slugs = first
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| &p["slug"])
                .collect::<Vec<_>>();
            json!({"status":200,"body":{"ok":true,"count":slugs.len()},"invalidate":slugs})
        }
        "edit.admin" | "edit.mine" if first.is_null() => error(404, "不存在"),
        "edit.mine" if first["user_id"] != *ctx => error(403, "无权限"),
        "edit.admin" | "edit.mine" => response(first.clone()),
        "edit.review" => {
            json!({"status":200,"body":{"ok":true,"request":first["request"]},"invalidate":published(&first["post"])})
        }
        "edit.create" => json!({"status":201,"body":{"ok":true,"request":first}}),
        "comment.create" => response(
            json!({"ok":true,"pending":true,"message":"评论已提交，等待管理员审核，通过后将显示"}),
        ),
        "comment.delete" => response(json!({"ok":true})),
        _ => error(500, "操作失败"),
    }
}

pub fn failure(op: &str, cause: &str, d: &Value) -> Value {
    match op {
        "comment.review" if cause == "Comment not found" => error(404, "评论不存在"),
        "comment.delete" => error(500, "删除失败"),
        "comment.create" => error(500, "提交失败，请重试"),
        "comment.list" => error(500, "读取失败"),
        "edit.create" if cause == "Cannot resubmit" => {
            error(409, "文章不属于本人，或原申请不存在/尚未拒绝，请刷新后重试")
        }
        "edit.create" => error(500, "提交失败"),
        "edit.list" | "edit.mine" | "edit.admin" => error(500, "查询失败"),
        "edit.review" | "article.patch" if d["editionConflict"] == true => error(409, cause),
        "edit.review" => match cause {
            "Request already reviewed" => error(409, "该请求已审核或内容已变更"),
            "Request target unavailable" => error(409, "文章已撤回或不属于申请人，请拒绝该申请"),
            "Request not found" | "Post not found" => error(404, "请求或文章不存在"),
            _ if d["code"] == "23505" => error(409, "目标 Slug 已存在，请重新提交"),
            _ => error(500, "操作失败"),
        },
        "article.create" if cause.contains("unique") => error(409, "该 slug 已存在"),
        "article.batch" if d["invalidJson"] == true => error(400, "无效的 JSON"),
        "article.batch" => error(500, "批量操作失败"),
        name if name.starts_with("article.") => error(500, "服务器错误"),
        _ => error(500, "操作失败"),
    }
}

#[cfg(test)]
mod tests {
    use crate::api::{begin, finish};
    use serde_json::json;
    #[test]
    fn only_session_actor_can_comment() {
        let mut d = json!({"op":"comment.create","name":"Reader","actor":7,"body":{"content":"  好  ","post_slug":"a","user_id":1,"user_name":"other"}});
        let result = begin(&d).unwrap();
        assert_eq!(
            result["calls"][0][1][0],
            json!({"user_id":7,"user_name":"Reader","post_slug":"a","content":"好","parent_id":null})
        );
        d["body"]["content"] = json!("😀".repeat(501));
        assert_eq!(begin(&d).unwrap()["status"], 400);
        d["actor"] = json!(null);
        assert_eq!(begin(&d).unwrap()["status"], 401);
    }
    #[test]
    fn reject_unprivileged_writes_before_body() {
        for op in [
            "article.create",
            "article.patch",
            "article.delete",
            "article.batch",
            "edit.review",
            "comment.review",
            "comment.delete",
        ] {
            let status =
                begin(&json!({"op":op,"admin":false,"actor":1,"params":{"id":"1"}})).unwrap();
            assert!(matches!(status["status"].as_i64(), Some(401 | 403)));
        }
    }
    #[test]
    fn submission_detail_requires_ownership() {
        let d = json!({"op":"edit.mine","context":7,"values":[{"user_id":5}]});
        assert_eq!(finish(&d).unwrap()["status"], 403);
    }
    #[test]
    fn batch_deduplicates_before_query() {
        let v=begin(&json!({"op":"article.batch","admin":true,"body":{"action":"publish","slugs":["a","b","a"]}})).unwrap();
        assert_eq!(v["calls"], json!([["publish", [["a", "b"]]]]));
    }
}
