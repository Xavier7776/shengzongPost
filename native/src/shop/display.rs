use super::*;
use layout::icon;

fn frame(row: &Value) -> Markup {
    let colors = match field(row, "rarity") {
        "rare" => "#60a5fa,#3b82f6",
        "epic" => "#a78bfa,#7c3aed",
        "legendary" => "#fbbf24,#f59e0b",
        _ => "#94a3b8,#64748b",
    };
    let avatar = html! {div class="rounded-full flex items-center justify-center text-white font-black" style=(format!("width:48px;height:48px;background:linear-gradient(135deg,{colors});font-size:16.8px;text-shadow:0 1px 4px rgba(0,0,0,.3)")){"✦"}};
    decorated(field(row, "css_key"), avatar)
}
pub(crate) fn decorated(key: &str, avatar: Markup) -> Markup {
    match key {
        "rose_gold" => {
            html! {div class="rounded-full p-1" style="background:linear-gradient(135deg,#f43f5e,#fbbf24,#f43f5e)"{(avatar)}}
        }
        "aurora" => {
            html! {div class="rounded-full p-1" style="background:conic-gradient(#06b6d4,#8b5cf6,#ec4899,#f59e0b,#06b6d4);animation:aurora-spin 3s linear infinite"{(avatar)}}
        }
        "diamond" => html! {div class="relative"{
            div class="absolute -inset-1.5 rounded-full" style="background:conic-gradient(#f43f5e,#f59e0b,#10b981,#3b82f6,#8b5cf6,#f43f5e);animation:aurora-spin 2s linear infinite;filter:blur(2px)"{}
            div class="relative"{(avatar)}
        }},
        _ => {
            let shadow = match key {
                "golden_ring" => {
                    "0 0 0 3px #fbbf24,0 0 0 6px #92400e,0 0 12px 2px rgba(251,191,36,.3)"
                }
                "neon_blue" => "0 0 0 3px #3b82f6,0 0 16px 4px rgba(59,130,246,.5)",
                "frost" => "0 0 0 3px rgba(186,230,253,.8),0 0 20px 6px rgba(186,230,253,.4)",
                "flame" => {
                    "0 0 10px 3px #ef4444,0 0 20px 6px #f97316,0 0 30px 8px rgba(239,68,68,.3)"
                }
                _ => return avatar,
            };
            html! {div style=(format!("border-radius:50%;box-shadow:{shadow}")){(avatar)}}
        }
    }
}
fn cursor(row: &Value) -> Markup {
    let src = if row["poster_url"].is_string() {
        field(row, "poster_url")
    } else if row["render_type"] == "gif" {
        field(row, "sprite_url")
    } else {
        ""
    };
    let src = layout::media(src);
    let w = (48. * row["frame_width"].as_f64().unwrap_or(1.)
        / row["frame_height"].as_f64().unwrap_or(1.).max(1.))
    .round()
    .clamp(1., 256.);
    html! {
        @if !src.is_empty(){img src=(src) data-preview draggable="false" alt=(field(row,"name")) style=(format!("width:{w}px;height:48px;object-fit:contain;image-rendering:auto"));}
        div hidden[!src.is_empty()] class="flex items-center justify-center" style="width:48px;height:48px;font-size:38.4px;animation:cursor-preview-bob 1.6s ease-in-out infinite"{(field(row,"emoji"))}
    }
}
fn slot(kind: &Kind, items: &Value, key: &str) -> Markup {
    let (name, css) = match key {
        "balance" => ("star", "w-7 h-7 fill-amber-400 text-amber-400"),
        "star" => ("star", "w-3.5 h-3.5 fill-amber-400 text-amber-400"),
        "check" => ("check", "w-3 h-3"),
        "common" => ("shield", "w-4 h-4 text-white"),
        "rare" => ("sparkles", "w-4 h-4 text-white"),
        "epic" => ("crown", "w-4 h-4 text-white"),
        "legendary" => ("gem", "w-4 h-4 text-white"),
        _ => {
            let id = key
                .strip_prefix("preview")
                .and_then(|id| id.parse::<i64>().ok());
            let Some(row) = rows(items).iter().find(|v| v["id"].as_i64() == id) else {
                return layout::empty();
            };
            return if kind.frames() {
                frame(row)
            } else {
                cursor(row)
            };
        }
    };
    icon(name, css)
}
fn balance(points: u64) -> String {
    let digits = points.to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',')
        }
        out.push(ch)
    }
    out
}
pub(super) fn catalog(kind: &Kind, data: &Value) -> Result<Markup> {
    let (items, equipped) = if kind.frames() {
        ("frames", "equippedFrameId")
    } else {
        ("effects", "equippedEffectId")
    };
    let items = &data[items];
    let commands: Vec<_> = rows(items)
        .iter()
        .map(|v| json!({"id":v["id"],"name":v["name"],"price":v["price"]}))
        .collect();
    let state = json!({"tab":kind.tab,"rows":items,"purchased":data["purchased"],"equipped":data[equipped],"points":data["points"],"balance":balance(data["points"].as_u64().unwrap_or(0))});
    let products = layout::view("ui.products", state, |k| slot(kind, items, k))?;
    let content = layout::view("ui.shop", json!(kind.tab), |k| match k {
        "back" => icon("arrow-left", "w-3.5 h-3.5"),
        _ => html! {div data-products data-rows=(json!(commands).to_string()){(products)}},
    })?;
    Ok(html! {div data-catalog=(kind.tab) hidden[!kind.frames()]{(content)}})
}
