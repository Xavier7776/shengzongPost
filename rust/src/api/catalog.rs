use super::{call, error, nonempty, pass, positive, response};
use serde_json::{Value, json};

fn page_number(item: &Value, default: u64, max: u64) -> u64 {
    nonempty(item)
        .map(|s| s.trim().parse::<i64>().unwrap_or(default as i64).max(1) as u64)
        .unwrap_or(default)
        .min(max)
}

pub(super) fn begin(op: &str, data: &Value) -> Value {
    let q = &data["query"];
    match op {
        "posts.list" if q["limit"].is_null() => pass("getAllPosts", json!([])),
        "posts.list" => {
            let n = positive(&q["limit"]).filter(|n| {
                *n <= 50
                    && q["limit"]
                        .as_str()
                        .is_some_and(|s| s.bytes().all(|b| b.is_ascii_digit()))
            });
            if let Some(size) = n {
                call("getPostsPaginated", json!([1, size]))
            } else {
                error(400, "无效的数量")
            }
        }
        "user.posts" | "user.likes" => match positive(&q["userId"]) {
            Some(id) => pass(
                if op == "user.posts" {
                    "getPostsByAuthor"
                } else {
                    "getUserLikedPosts"
                },
                json!([id]),
            ),
            None => error(400, "缺少 userId"),
        },
        "skills.detail" => call("getSkillBySlug", json!([data["params"]["slug"]])),
        "skills.list" => {
            let page = page_number(&q["page"], 1, 2147483647);
            let size = page_number(&q["pageSize"], 12, 50);
            let mut options = json!({"page":page,"pageSize":size,"sort":nonempty(&q["sort"]).unwrap_or("updated_at"),"order":nonempty(&q["order"]).unwrap_or("desc")});
            for key in ["category", "source_type", "search"] {
                if let Some(s) = nonempty(&q[key]) {
                    options[key] = s.into()
                }
            }
            let mut calls = vec![json!(["getSkills", [options]])];
            if q["includeCategories"] == "1" {
                calls.push(json!(["getSkillCategories", []]))
            }
            json!({"calls":calls,"context":{"page":page,"pageSize":size}})
        }
        "trending" => {
            let period = nonempty(&q["period"]).unwrap_or("daily");
            let limit = page_number(&q["limit"], 30, 50);
            let ranked = match period {
                "growth" => json!(["getGrowthRanking", [limit]]),
                "daily" | "weekly" => json!(["getTrending", [period, limit]]),
                _ => return error(400, "Invalid period"),
            };
            json!({"calls":[ranked,["getTrendingLanguages",[period]]],"context":period})
        }
        _ => error(404, "无效路由"),
    }
}
pub(super) fn finish(op: &str, values: &Value, ctx: &Value) -> Value {
    let first = &values[0];
    match op {
        "posts.list" => response(first["posts"].clone()),
        "skills.detail" if first.is_null() => error(404, "技能不存在"),
        "skills.detail" => response(first.clone()),
        "skills.list" => {
            let total = first["total"].as_u64().unwrap_or(0);
            let size = ctx["pageSize"].as_u64().unwrap_or(12).max(1);
            let mut body = json!({"skills":first["skills"],"total":total,"page":ctx["page"],"pageSize":size,"totalPages":total.div_ceil(size)});
            if let Some(categories) = values.get(1) {
                body["categories"] = categories.clone()
            }
            response(body)
        }
        "trending" => {
            let (items, at) = if ctx == "growth" {
                (first, &first[0]["crawled_at"])
            } else {
                (&first["trending"], &first["crawledAt"])
            };
            json!({"status":200,"cache":"public, s-maxage=300, stale-while-revalidate=600",
            "body":{"trending":items,"period":ctx,"crawledAt":at,"total":items.as_array().map_or(0,Vec::len),"languages":values[1]}})
        }
        _ => error(404, "无效路由"),
    }
}
