//! Spaced review for notes. The queue contains card positions, never note bodies.
use crate::{Reply, notebook::text};
use serde_json::{Value, json};

const DAY: i64 = 86_400_000;
pub fn interval(d: &Value) -> Reply {
    let mins = d["previous"].as_f64().unwrap_or(0.);
    let days = match d["grade"].as_str() {
        Some("again") => return Ok(json!(10)),
        Some("hard") => (mins / 1440. * 0.6).round().max(1.),
        _ if mins <= 10. => 3.,
        _ => (mins / 1440. * 2.3).round().max(2.),
    };
    Ok(json!(days.min(180.) as i64 * 1440))
}
pub fn settings(d: &Value) -> bool {
    matches!((d["goal"].as_u64(),d["newLimit"].as_u64()),(Some(g @ 1..=100),Some(n)) if n<=g)
        && text(&d["focus"], 60).is_some()
        && d["weakFirst"].is_boolean()
}
struct Card {
    index: usize,
    new: bool,
    priority: u8,
    due: i64,
    retry: bool,
}
pub fn schedule(d: &Value) -> Reply {
    let s = &d["settings"];
    let goal = s["goal"].as_u64().ok_or("无效目标")? as usize;
    let limit = s["newLimit"].as_u64().unwrap_or(0) as usize;
    let completed = d["completed"].as_u64().unwrap_or(0) as usize;
    let introduced = d["introduced"].as_u64().unwrap_or(0) as usize;
    let now = d["now"].as_i64().ok_or("无效时间")?;
    let reset = (now + DAY / 3).div_euclid(DAY) * DAY + DAY * 2 / 3;
    let mut waiting: Vec<_> = d["cards"]
        .as_array()
        .ok_or("无效卡片")?
        .iter()
        .enumerate()
        .map(|(index, c)| Card {
            index,
            new: c["attempts"] == 0,
            priority: 2 * u8::from(s["weakFirst"] == true && c["weak"] == true)
                + u8::from(s["focus"] != "" && s["focus"] == c["folder"]),
            due: c["due"].as_i64().unwrap_or_default(),
            retry: c["retry"] == true,
        })
        .collect();
    waiting.sort_by_key(|c| (c.new, std::cmp::Reverse(c.priority), c.due));
    let remaining = goal.saturating_sub(completed);
    let (mut slots, mut fresh) = (remaining, limit.saturating_sub(introduced));
    let (mut all, mut today, mut backlog) = (vec![], vec![], vec![]);
    let mut next: Option<i64> = None;
    for c in waiting {
        if c.due > now {
            next = Some(next.map_or(c.due, |n| n.min(c.due)));
            backlog.push(c);
            continue;
        }
        all.push(c.index);
        if c.retry || slots > 0 && (!c.new || fresh > 0) {
            today.push(c.index);
            if !c.retry {
                slots -= 1
            }
            if c.new {
                fresh = fresh.saturating_sub(1)
            }
        } else {
            backlog.push(c)
        }
    }
    // A retry within the same Shanghai day does not consume another daily slot.
    let mut forecast = vec![today.len()];
    backlog.retain(|c| {
        if c.due <= now || c.due >= reset || !c.retry && slots == 0 {
            return true;
        }
        if !c.retry {
            slots -= 1
        }
        forecast[0] += 1;
        false
    });
    for day in 1..7 {
        let (mut count, mut added) = (0, 0);
        backlog.retain(|c| {
            if count == goal || c.due >= reset + day * DAY || c.new && added >= limit {
                return true;
            }
            count += 1;
            if c.new {
                added += 1
            }
            false
        });
        forecast.push(count)
    }
    let queue = if d["unlimited"] == true { &all } else { &today };
    Ok(
        json!({"indices":&queue[..queue.len().min(20)],"due":queue.len(),"next":next,
        "remaining":remaining,"forecast":forecast,"missed":all.len()-today.len(),"reset":reset}),
    )
}

pub fn candidates(d: &Value) -> Reply {
    let selected = d["pool"]
        .as_array()
        .ok_or("题目列表无效")?
        .iter()
        .enumerate()
        .filter_map(|(i, q)| {
            let project = q["project"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or("未分项目");
            let include = match d["scope"].as_str() {
                Some("全部") => true,
                Some("收藏") => q["fav"] == true,
                _ => q["mistakes"].as_i64().is_some_and(|x| x > 0),
            };
            (include && q["archived"] != true && (d["project"] == "" || d["project"] == project))
                .then_some(i)
        })
        .collect::<Vec<_>>();
    Ok(json!(selected))
}
pub fn draw(d: &Value) -> Reply {
    let n = d["size"].as_u64().ok_or("题目数无效")? as usize;
    let samples = d["samples"].as_array().ok_or("抽题序列无效")?;
    let mut order: Vec<_> = (0..n).collect();
    for (i, r) in samples.iter().take(n).enumerate() {
        let r = r
            .as_f64()
            .filter(|r| (0.0..1.0).contains(r))
            .ok_or("抽题序列无效")?;
        order.swap(i, i + (r * (n - i) as f64) as usize);
    }
    order.truncate(samples.len());
    Ok(json!(order))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retry_after_goal_and_midnight() {
        let v=schedule(&json!({"settings":{"goal":1,"newLimit":1},"completed":1,"now":57599999,
         "cards":[{"attempts":1,"due":0,"retry":true},{"attempts":0,"due":0},{"attempts":1,"due":57600000}]})).unwrap();
        assert_eq!(v["indices"], json!([0]));
        assert_eq!(v["forecast"], json!([1, 1, 1, 0, 0, 0, 0]));
        assert_eq!(v["reset"], 57600000);
    }
    #[test]
    fn repeat_does_not_duplicate_cards() {
        assert_eq!(
            draw(&json!({"size":4,"samples":[0.99,0.0,0.99]})).unwrap(),
            json!([3, 1, 0])
        );
    }
}
