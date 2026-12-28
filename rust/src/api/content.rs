//! Public lists and administrative changes to the home page, gallery and projects.
use super::{call, error, pass, positive, response};
use serde_json::{Value, json};

fn trimmed(value: &Value) -> Option<&str> {
    value.as_str().map(str::trim).filter(|s| !s.is_empty())
}

fn project(body: &Value, id: Option<u64>) -> Value {
    let creating = id.is_none();
    let mut record = json!({});
    for key in [
        "slug",
        "name",
        "tagline",
        "description",
        "content",
        "cover_image",
        "cover_public_id",
        "demo_url",
        "github_url",
        "year",
    ] {
        if creating || body.get(key).is_some() {
            record[key] = json!(trimmed(&body[key]));
        }
    }
    if creating && (record["slug"].is_null() || record["name"].is_null()) {
        return error(400, "slug 和名称不能为空");
    }
    for key in ["tech_stack", "highlights", "attachments"] {
        if creating || body.get(key).is_some() {
            record[key] = if body[key].is_array() {
                body[key].clone()
            } else {
                json!([])
            }
        }
    }
    if creating || body.get("sort_order").is_some() {
        let sort = &body["sort_order"];
        record["sort_order"] = sort
            .as_i64()
            .or_else(|| sort.as_str()?.trim().parse().ok())
            .unwrap_or_default()
            .into();
    }
    if creating || body.get("enabled").is_some() {
        record["enabled"] = body["enabled"].as_bool().unwrap_or(creating).into()
    }
    let mut plan = match id {
        Some(id) => call("updateProject", json!([id, record])),
        None => call("createProject", json!([record])),
    };
    plan["links"] = json!([body["demo_url"], body["github_url"]]);
    plan["invalidate"] = true.into();
    plan
}

pub(super) fn begin(op: &str, data: &Value) -> Value {
    let admin = data["admin"] == true;
    match op {
        "content.gallery" => return pass("getAllGalleryImages", json!([])),
        "content.projects" => {
            return pass(
                if admin {
                    "getAllProjectsAdmin"
                } else {
                    "getEnabledProjects"
                },
                json!([]),
            );
        }
        "content.slides" => {
            return pass(
                if admin {
                    "getAllHeroSlides"
                } else {
                    "getEnabledHeroSlides"
                },
                json!([]),
            );
        }
        _ => {}
    }
    let id = positive(&data["params"]["id"]);
    if !op.ends_with(".create") && id.is_none() {
        return error(400, "参数错误");
    }
    match op {
        "content.projects.delete" => {
            return json!({"calls":[["deleteProject",[id]]],"asset":"optional","invalidate":true});
        }
        "content.gallery.delete" => {
            return json!({"calls":[["deleteGalleryImage",[id]]],"asset":"required"});
        }
        "content.slides.delete" => return call("deleteHeroSlide", json!([id])),
        _ => {}
    }
    let Some(body) = data.get("body") else {
        return json!({"read":"json"});
    };
    match op {
        "content.projects.create" | "content.projects.update" => project(body, id),
        "content.gallery.update" => call("updateGalleryImage", json!([id, body])),
        "content.slides.update" => call("updateHeroSlide", json!([id, body])),
        "content.slides.create" => {
            let mut slide = json!({});
            for key in ["img", "title", "subtitle"] {
                let Some(s) = trimmed(&body[key]) else {
                    return error(400, "图片 URL、标题和描述不能为空");
                };
                slide[key] = s.into()
            }
            if let Some(sort) = body.get("sort_order") {
                slide["sort_order"] = sort.clone()
            }
            call("createHeroSlide", json!([slide]))
        }
        _ => error(404, "无效路由"),
    }
}

pub(super) fn finish(op: &str, first: &Value) -> Value {
    match op {
        "content.projects.create" | "content.projects.update" => {
            response(json!({"ok":true,"project":first}))
        }
        "content.slides.create" | "content.slides.update" => {
            response(json!({"ok":true,"slide":first}))
        }
        "content.slides.delete" | "content.projects.delete" => response(json!({"ok":true})),
        "content.gallery.update" => response(json!({"success":true,"image":first})),
        "content.gallery.delete" => response(json!({"success":true})),
        _ => error(404, "无效路由"),
    }
}

pub(super) fn failure(op: &str, cause: &str) -> Value {
    match op {
        "content.projects.create" | "content.projects.update"
            if cause.contains("unique") || cause.contains("duplicate") =>
        {
            error(409, "slug 已存在，请更换")
        }
        "content.projects.create" | "content.projects.update" => error(500, "操作失败，请稍后再试"),
        "content.gallery" => error(500, "获取失败"),
        "content.slides.create" => error(500, "创建失败"),
        "content.slides.update" | "content.gallery.update" => error(500, "更新失败"),
        name if name.ends_with(".delete") => error(500, "删除失败"),
        _ => error(500, "读取失败"),
    }
}
