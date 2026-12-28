use super::{call, error, nonempty, pass, positive, response};
use serde_json::{Value, json};

pub(super) fn begin(op: &str, data: &Value) -> Value {
    match op {
        "admin.users" => return pass("getAllUsers", json!([])),
        "admin.stats" => {
            let range = match data["query"]["range"].as_str() {
                Some(r @ ("30d" | "90d" | "all")) => r,
                _ => "7d",
            };
            return json!({"calls":[["getVisitorStats",[range]],["getVisitorDailyTrend",[range]],["getTopPages",[range,10]],["getTopReferrers",[range,10]]],"context":range});
        }
        "admin.frames" => return call("getAllFramesAdmin", json!([])),
        "admin.cursors" => return call("getAllCursorEffectsAdmin", json!([])),
        _ => {}
    }
    let frame = op.starts_with("admin.frames.");
    let create = op.ends_with(".create");
    let id = positive(&data["params"]["id"]);
    if !create && id.is_none() {
        return error(400, "参数错误");
    }
    if op.ends_with(".delete") {
        return call(
            if frame {
                "deleteFrame"
            } else {
                "deleteCursorEffect"
            },
            json!([id]),
        );
    }
    let Some(item) = data.get("body") else {
        return json!({"read":"json"});
    };
    if create {
        if nonempty(&item["key"]).is_none()
            || nonempty(&item["name"]).is_none()
            || (frame && nonempty(&item["css_key"]).is_none())
        {
            return error(
                400,
                if frame {
                    "key、name、css_key 必填"
                } else {
                    "key 和 name 必填"
                },
            );
        }
        if item["price"].as_u64().is_none() {
            return error(400, "价格必须 ≥ 0");
        }
    }
    if (create || nonempty(&item["rarity"]).is_some())
        && !matches!(
            item["rarity"].as_str(),
            Some("common" | "rare" | "epic" | "legendary")
        )
    {
        return error(400, "稀有度必须是 common/rare/epic/legendary");
    }
    if !frame
        && (create || nonempty(&item["render_type"]).is_some())
        && !matches!(item["render_type"].as_str(), Some("sprite_sheet" | "gif"))
    {
        return error(400, "render_type 必须是 sprite_sheet 或 gif");
    }
    if !create {
        return call(
            if frame {
                "updateFrame"
            } else {
                "updateCursorEffect"
            },
            json!([id, item]),
        );
    }
    let mut record = json!({"key":item["key"],"name":item["name"],"description":item["description"],
       "price":item["price"],"rarity":item["rarity"],"enabled":item["enabled"].as_bool().unwrap_or(true)});
    if frame {
        record["css_key"] = item["css_key"].clone();
        return call("createFrame", json!([record]));
    }
    for field in ["render_type", "poster_url", "sprite_url"] {
        record[field] = item[field].clone()
    }
    let gif = item["render_type"] == "gif";
    let defaults = json!({"cols":if gif{1}else{8},"rows":if gif{1}else{9},"fps":10,"frame_width":192,"frame_height":208,
       "scale":96,"follow_easing":0.13,"emoji":"👻","state_map":r#"{"idle":0,"runRight":1,"runLeft":2}"#});
    for (key, value) in defaults.as_object().unwrap() {
        let fixed = gif
            && matches!(
                key.as_str(),
                "cols" | "rows" | "fps" | "frame_width" | "frame_height"
            );
        record[key] = if fixed || item[key].is_null() {
            value
        } else {
            &item[key]
        }
        .clone();
    }
    call("createCursorEffect", json!([record]))
}
pub(super) fn finish(op: &str, values: &Value, context: &Value) -> Value {
    let first = &values[0];
    match op {
        "admin.stats" => response(
            json!({"range":context,"stats":first,"dailyTrend":values[1],"topPages":values[2],"topReferrers":values[3]}),
        ),
        "admin.frames" => response(json!({"frames":first})),
        "admin.cursors" => response(json!({"effects":first})),
        "admin.frames.delete" | "admin.cursors.delete" => response(json!({"success":true})),
        "admin.frames.create" | "admin.frames.update" => {
            response(json!({"success":true,"frame":first}))
        }
        "admin.cursors.create" | "admin.cursors.update" => {
            response(json!({"success":true,"effect":first}))
        }
        _ => error(404, "无效路由"),
    }
}
pub(super) fn failure(op: &str, cause: &str) -> Value {
    match op {
        "admin.users" => error(500, "服务器错误"),
        "admin.stats" => error(500, "查询失败"),
        "admin.frames" | "admin.cursors" => error(500, "读取失败"),
        "admin.frames.create" | "admin.cursors.create"
            if cause.contains("duplicate") || cause.contains("unique") =>
        {
            error(400, "key 已存在，请换一个")
        }
        _ => error(500, "操作失败，请稍后再试"),
    }
}
