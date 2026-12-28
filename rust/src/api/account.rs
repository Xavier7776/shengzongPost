use super::{COST, call, error, nonempty, pass, positive};
use crate::desk;
use serde_json::{Value, json};

fn text(v: &Value, default: &str, limit: usize) -> String {
    let s = v.as_str().unwrap_or(default);
    String::from_utf16_lossy(&s.encode_utf16().take(limit).collect::<Vec<_>>())
}

fn shop(op: &str, uid: Option<u64>, body: &Value) -> Value {
    let frames = op.starts_with("frames.");
    let (list, owned, current, item, buy, equip) = if frames {
        (
            "getAllFrames",
            "getUserFrames",
            "getUserEquippedFrame",
            "frameId",
            "purchaseFrame",
            "equipFrame",
        )
    } else {
        (
            "getAllCursorEffects",
            "getUserCursorEffects",
            "getUserEquippedCursorEffect",
            "effectId",
            "purchaseCursorEffect",
            "equipCursorEffect",
        )
    };
    if op.ends_with(".list") {
        return if let Some(user) = uid {
            json!({"calls":[[list,[]],[owned,[user]],[current,[user]],["getPoints",[user]]]})
        } else {
            call(list, json!([]))
        };
    }
    let unequip = op.ends_with(".equip") && body.get(item).is_some_and(Value::is_null);
    let id = body[item]
        .as_u64()
        .filter(|n| (1..=9007199254740991).contains(n));
    if id.is_none() && !unequip {
        return error(400, "参数错误");
    }
    let method = if op.ends_with(".buy") { buy } else { equip };
    json!({"calls":[[method,[uid,id]]],"context":id})
}

pub(super) fn begin(op: &str, data: &Value, uid: Option<u64>) -> Value {
    let q = &data["query"];
    let body = &data["body"];
    let bad = || error(400, "参数错误");
    match op {
        "frames.list" | "cursors.list" | "frames.equip" | "cursors.equip" | "frames.buy"
        | "cursors.buy" => shop(op, uid, body),
        "notifications.list" => {
            let page = positive(&q["page"]).unwrap_or(1).min(2147483647);
            let size = if q["pageSize"].is_null() {
                20
            } else {
                positive(&q["pageSize"]).unwrap_or(1).min(50)
            };
            json!({"calls":[["getNotifications",[uid,size,(page-1)*size]]],"context":{"page":page,"pageSize":size}})
        }
        "notifications.read" => match nonempty(&body["notification_id"]) {
            Some(id) => call("markNotificationAsRead", json!([id, uid])),
            None => error(400, "缺少 notification_id"),
        },
        "notifications.all" => call("markAllNotificationsAsRead", json!([uid])),
        "notifications.count" => call("getUnreadNotificationCount", json!([uid])),
        "points" if nonempty(&q["userId"]).is_some() => match positive(&q["userId"]) {
            Some(id) => call("getPoints", json!([id])),
            None => bad(),
        },
        "points" => json!({"calls":[["getPoints",[uid]],["getPointHistory",[uid,30]]]}),
        "bookmark.get" => match nonempty(&q["slug"]) {
            Some(slug) => call("isBookmarked", json!([slug, uid])),
            None => pass("getUserBookmarks", json!([uid])),
        },
        "reaction.get" => match nonempty(&q["slug"]) {
            Some(slug) => {
                if uid.is_some() {
                    pass("getPostReactions", json!([slug, uid]))
                } else {
                    pass("getPostReactions", json!([slug]))
                }
            }
            None => error(400, "缺少 slug"),
        },
        "post.view" | "bookmark.toggle" | "reaction.toggle" => {
            let Some(slug) = nonempty(&body["slug"]) else {
                return if op == "reaction.toggle" {
                    bad()
                } else {
                    error(400, "缺少 slug")
                };
            };
            match op {
                "post.view" => {
                    let mut calls = vec![json!(["incrementViewCount", [slug]])];
                    if let Some(id) = uid {
                        calls.push(json!(["rewardPostRead", [id, slug]]))
                    }
                    json!({"quota":"post-view","serial":true,"calls":calls})
                }
                "bookmark.toggle" => {
                    json!({"quota":"interaction","calls":[["toggleBookmark",[slug,uid]]]})
                }
                _ if matches!(body["type"].as_str(), Some("like" | "dislike")) => {
                    json!({"quota":"interaction","serial":true,"calls":[["toggleReaction",[slug,uid,body["type"]]],["getPostReactions",[slug,uid]]]})
                }
                _ => bad(),
            }
        }
        "follow.get" => {
            if let Some(id) = positive(&q["userId"]) {
                match q["list"].as_str() {
                    Some("following") => return pass("getFollowing", json!([id])),
                    Some("followers") => return pass("getFollowers", json!([id])),
                    _ => {}
                }
            }
            let Some(target) = positive(&q["targetId"]) else {
                return bad();
            };
            if uid.is_some() {
                json!({"calls":[["getFollowStatus",[uid,target]],["getFollowCounts",[target]]]})
            } else {
                call("getFollowCounts", json!([target]))
            }
        }
        "follow.toggle" => match positive(&body["targetId"]) {
            Some(target) if Some(target) != uid => {
                json!({"serial":true,"calls":[["toggleFollow",[uid,target]],["getFollowCounts",[target]]]})
            }
            _ => bad(),
        },
        "research.points" => call("getPoints", json!([uid])),
        "research.charge" => {
            let id = body["requestId"]
                .as_str()
                .unwrap_or_default()
                .to_ascii_lowercase();
            if !desk::uuid(&id)
                || id.as_bytes()[14] != b'4'
                || !matches!(id.as_bytes()[19], b'8' | b'9' | b'a' | b'b')
            {
                return error(400, "请求编号无效");
            }
            call("chargeResearch", json!([uid, id, COST]))
        }
        "research.list" => call("getResearchReports", json!([uid])),
        "research.detail" | "research.delete" => {
            let Some(id) = positive(&data["params"]["id"]) else {
                return error(400, "无效的研报 ID");
            };
            call(
                if op == "research.detail" {
                    "getResearchReportById"
                } else {
                    "deleteResearchReport"
                },
                json!([uid, id]),
            )
        }
        "research.create" => {
            let topic = text(&body["topic"], "", 500);
            if topic.is_empty() {
                return error(400, "缺少研究主题");
            }
            let elapsed = &body["elapsed_seconds"];
            let seconds = elapsed
                .as_f64()
                .or_else(|| elapsed.as_str()?.parse().ok())
                .filter(|v| v.is_finite())
                .unwrap_or(0.);
            call(
                "createResearchReport",
                json!([{
                  "user_id":uid,"topic":topic,"model":text(&body["model"],"",100),"language":text(&body["language"],"中文",50),
                  "status":text(&body["status"],"finished",50),"report_content":body["report_content"].as_str().unwrap_or_default(),
                  "elapsed_seconds":seconds,
                }]),
            )
        }
        _ => error(404, "无效路由"),
    }
}
