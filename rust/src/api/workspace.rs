use super::{call, error};
use crate::study;
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn private(mut reply: Value) -> Value {
    reply["cache"] = "private, no-store".into();
    reply
}
fn invalid(msg: &str) -> Value {
    private(error(400, msg))
}
fn snapshot_version(body: &Value) -> Option<u64> {
    body["revision"].as_u64().filter(|n| *n < 2147483647)
}

fn records(uid: u64, body: &Value) -> Option<Value> {
    let entry = &body["entry"];
    match body["type"].as_str()? {
        "create" => {
            let item = study::entry(entry, true)?;
            if !item["id"].as_str()?.starts_with("web:") {
                return None;
            }
            Some(json!({"calls":[["insertStudyRecords",[uid,[item]]]],"context":"create"}))
        }
        "import" => {
            let rows = body["records"].as_array()?;
            if !(1..=200).contains(&rows.len()) {
                return None;
            }
            let items = rows
                .iter()
                .map(|row| study::entry(row, true))
                .collect::<Option<Vec<_>>>()?;
            Some(json!({"calls":[["insertStudyRecords",[uid,items,true]]],"context":"import"}))
        }
        kind @ ("update" | "delete") => {
            let id = &body["id"];
            let revision = snapshot_version(body)?;
            if !study::id(id) || revision == 0 {
                return None;
            }
            Some(if kind == "update" {
                call(
                    "updateStudyRecord",
                    json!([uid, id, revision, study::entry(entry, false)?]),
                )
            } else {
                call("deleteStudyRecord", json!([uid, id, revision]))
            })
        }
        _ => None,
    }
}

// Only workbook structure is needed. The host retains the original cells,
// formula values and formatting, including numeric values and their precision.
fn workbook(data: &Value) -> bool {
    let Some(order) = data["sheetOrder"].as_array() else {
        return false;
    };
    if !data["id"].as_str().is_some_and(|s| !s.is_empty())
        || !data["name"].is_string()
        || !data["sheets"].is_object()
        || !(1..=100).contains(&order.len())
    {
        return false;
    }
    let mut seen = BTreeSet::new();
    order.iter().all(|key| {
        let Some(id) = key.as_str() else { return false };
        let sheet = &data["sheets"][id];
        seen.insert(id)
            && sheet["id"] == *key
            && sheet["rowCount"]
                .as_u64()
                .is_some_and(|n| (1..=1_000_000).contains(&n))
            && sheet["columnCount"]
                .as_u64()
                .is_some_and(|n| (1..=16384).contains(&n))
    })
}

pub(super) fn begin(op: &str, uid: Option<u64>, data: &Value) -> Value {
    let Some(uid) = uid else {
        return private(error(
            401,
            match op {
                "study.device.get" | "study.device.write" => "请使用管理员账号登录。",
                "workbook.get" => "请先登录后使用研究表格",
                "workbook.save" => "登录已失效，请重新登录后保存",
                _ => "请重新登录管理员账号。",
            },
        ));
    };
    let read = match op {
        "workbook.get" => Some(("getResearchWorkbook", "workbook")),
        "study.device.get" => Some(("studyDevice", "device")),
        "study.plan.get" => Some(("loadStudyPlan", "plan")),
        "study.records.get" => Some(("listStudyRecords", "records")),
        _ => None,
    };
    if let Some((name, key)) = read {
        return json!({"calls":[[name,[uid]]],"wrap":key,"cache":"private, no-store"});
    }
    let Some(body) = data.get("body") else {
        return json!({"read":if op=="workbook.save"{"workbook"}else{"json"}});
    };
    match op {
        "study.device.write" => match body["action"].as_str() {
            Some("pair") => json!({"calls":[["createStudyPairing",[uid]]],"context":"pair"}),
            Some("revoke") => call("revokeStudyDevice", json!([uid])),
            _ => invalid("无效操作。"),
        },
        "study.records.write" => {
            records(uid, body).unwrap_or_else(|| invalid("学习记录格式无效。"))
        }
        "study.plan.save" => match (study::plan(&body["snapshot"]), snapshot_version(body)) {
            (Some(plan), Some(rev)) => call("saveStudyPlan", json!([uid, plan, rev])),
            _ => invalid("计划设置格式有误。"),
        },
        "workbook.save" => match snapshot_version(body) {
            Some(rev) if workbook(&body["snapshot"]) => {
                json!({"calls":[["saveResearchWorkbook",[uid,null,rev]]],"attachWorkbook":true})
            }
            _ => invalid("表格数据或版本无效"),
        },
        _ => private(error(404, "无效路由")),
    }
}

pub(super) fn finish(op: &str, value: &Value, ctx: &Value) -> Value {
    let ok = |body| private(super::response(body));
    let conflict = |msg| private(error(409, msg));
    match op {
        "study.device.write" if ctx == "pair" => ok(json!({"code":value,"expiresInMinutes":10})),
        "study.device.write" => ok(json!({"disconnected":true})),
        "study.records.write" if ctx == "import" => {
            ok(json!({"inserted":value.as_array().map_or(0,Vec::len)}))
        }
        "study.records.write" if ctx == "create" || (!value.is_null() && value != false) => {
            ok(json!({"saved":true}))
        }
        "study.records.write" => conflict("这条记录已变更，请刷新页面后重试。"),
        "study.plan.save" if value.is_null() => {
            conflict("另一个页面已保存新版本。请重新读取已保存的计划后再调整。")
        }
        "study.plan.save" => ok(json!({"plan":value})),
        "workbook.save" if value.is_null() => {
            conflict("其他标签页已保存新版本。请先下载当前副本，再刷新页面恢复云端版本。")
        }
        "workbook.save" => ok(json!({"workbook":value})),
        _ => private(error(404, "无效路由")),
    }
}
pub(super) fn failure(op: &str) -> Value {
    private(error(
        500,
        match op {
            "study.device.get" => "暂时无法读取设备状态。",
            "study.plan.get" => "暂时无法读取计划。",
            "study.records.get" => "暂时无法读取学习记录，请重试。",
            "workbook.get" => "读取表格失败，请重试",
            "workbook.save" => "保存失败，编辑内容仍保留在当前页面，请重试",
            _ => "请求暂不可用，请稍后重试",
        },
    ))
}
