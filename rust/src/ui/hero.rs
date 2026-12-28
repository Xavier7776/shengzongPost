use super::*;

pub fn action(s: &Value) -> Reply {
    let count = s["count"].as_u64().unwrap_or(1).max(1);
    let mut current = s["current"].as_u64().unwrap_or(0) % count;
    let mut paused = s["paused"] == true;
    match s["action"].as_str().unwrap_or_default() {
        "prev" => current = if current == 0 { count - 1 } else { current - 1 },
        "next" => current = (current + 1) % count,
        "pause" => paused = !paused,
        id => {
            if let Ok(n) = id.parse::<u64>()
                && n < count
            {
                current = n
            }
        }
    }
    Ok(json!({"current":current,"paused":paused}))
}

fn controls(slides: &[Value], current: usize, paused: bool) -> Vec<Node> {
    if slides.len() < 2 {
        return vec![];
    }
    let mut dots=slides.iter().enumerate().map(|(i,item)|{
        let active=i==current;
        let style=if active {"bg-white w-8"}else{"bg-white/50 w-3 hover:bg-white/70"};
        let dot=element("span",json!({"aria-hidden":true,"className":format!("h-1.5 rounded-full transition-all duration-500 {style}")}),vec![]);
        element("button",json!({
            "action":i.to_string(),"aria-label":format!("查看第 {} 张：{}",i+1,item["title"].as_str().unwrap_or_default()),
            "aria-pressed":active,"className":"flex h-8 w-8 items-center justify-center rounded-full focus-visible:outline focus-visible:outline-2 focus-visible:outline-white"
        }),vec![dot])
    }).collect::<Vec<_>>();
    dots.push(element("button",json!({"action":"pause","aria-label":if paused {"继续自动播放"} else {"暂停自动播放"},"className":"min-h-8 rounded-lg bg-gray-900/90 px-3 text-xs font-semibold text-white focus-visible:outline focus-visible:outline-2 focus-visible:outline-white"}),vec![text(if paused {"播放"}else{"暂停"})]));
    vec![
        element(
            "button",
            json!({"action":"prev","aria-label":"上一张","className":"absolute left-4 top-1/2 -translate-y-1/2 w-10 h-10 bg-white/90 hover:bg-white rounded-full flex items-center justify-center shadow-md backdrop-blur-sm transition-all duration-200 hover:scale-110 z-10"}),
            vec![slot("left")],
        ),
        element(
            "button",
            json!({"action":"next","aria-label":"下一张","className":"absolute right-4 top-1/2 -translate-y-1/2 w-10 h-10 bg-white/90 hover:bg-white rounded-full flex items-center justify-center shadow-md backdrop-blur-sm transition-all duration-200 hover:scale-110 z-10"}),
            vec![slot("right")],
        ),
        block(
            "absolute bottom-4 left-1/2 -translate-x-1/2 flex items-center gap-2 z-10",
            dots,
        ),
    ]
}

fn photo(i: usize, item: &Value, current: usize) -> Node {
    let effect = if i == current {
        "opacity-100 scale-100"
    } else {
        "opacity-0 scale-[1.03]"
    };
    let mut props = json!({
        "key":format!("slide-{i}"),"src":item["src"],"alt":item["title"],
        "loading":if i==0 {"eager"} else {"lazy"},
        "fetchPriority":if i==0 {"high"} else {"low"},"decoding":"async",
        "className":format!("absolute inset-0 w-full h-full object-cover transition-all duration-[1000ms] ease-in-out {effect}")
    });
    for attr in ["srcSet", "sizes"] {
        if item[attr].is_string() {
            props[attr] = item[attr].clone()
        }
    }
    element("img", props, vec![])
}

pub fn render(s: &Value) -> Reply {
    let slides = s["slides"]
        .as_array()
        .filter(|v| !v.is_empty())
        .ok_or("没有轮播图")?;
    let current = s["current"].as_u64().unwrap_or_default() as usize % slides.len();
    let item = &slides[current];
    let headline = element(
        "div",
        json!({}),
        vec![
            label(
                "h1",
                "text-[clamp(2rem,5vw,4rem)] font-black tracking-tighter leading-[1.05] text-gray-900 mb-4 max-w-3xl",
                item["title"].as_str().unwrap_or_default(),
            ),
            label(
                "p",
                "text-base text-gray-500 leading-relaxed max-w-2xl",
                item["subtitle"].as_str().unwrap_or_default(),
            ),
        ],
    );
    let secondary = "inline-flex items-center gap-2 border border-gray-200 text-gray-600 px-6 py-3 rounded-2xl font-bold text-sm hover:border-blue-200 hover:bg-blue-50 hover:text-blue-700 transition-colors active:bg-blue-100";
    let links = block(
        "flex flex-wrap items-center gap-2 sm:gap-4 mt-8 max-sm:[&>a]:px-3",
        vec![
            element(
                "link",
                json!({"href":"/work","className":"inline-flex items-center gap-2 bg-gray-900 text-white px-6 py-3 rounded-2xl font-bold text-sm hover:bg-blue-600 transition-colors active:bg-blue-800 group"}),
                vec![text("查看作品"), slot("arrow")],
            ),
            element(
                "link",
                json!({"href":"/blog","className":secondary}),
                vec![text("技术随笔")],
            ),
            element(
                "link",
                json!({"href":"/notes","className":secondary}),
                vec![slot("pen"), text("笔记")],
            ),
        ],
    );
    let mut images = slides
        .iter()
        .enumerate()
        .map(|(i, item)| photo(i, item, current))
        .collect::<Vec<_>>();
    images.extend(controls(slides, current, s["paused"] == true));
    tree(vec![element(
        "section",
        json!({"className":"relative bg-[#FAFAF8] pt-24 pb-16"}),
        vec![
            block("max-w-6xl mx-auto px-6 mb-8", vec![headline, links]),
            block(
                "max-w-6xl mx-auto px-6",
                vec![block(
                    "relative rounded-3xl overflow-hidden aspect-[16/7] shadow-xl shadow-gray-200/60 bg-gray-100 group",
                    images,
                )],
            ),
            block(
                "max-w-6xl mx-auto px-6 mt-12",
                vec![block(
                    "h-px bg-gradient-to-r from-transparent via-gray-200 to-transparent",
                    vec![],
                )],
            ),
        ],
    )])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wraps_and_preserves_pause() {
        assert_eq!(
            action(&json!({"count":3,"action":"prev","paused":true})).unwrap(),
            json!({"current":2,"paused":true})
        );
        assert_eq!(
            action(&json!({"count":3,"current":2,"action":"next"})).unwrap()["current"],
            0
        );
        assert_eq!(
            action(&json!({"count":0,"action":"next"})).unwrap()["current"],
            0
        );
        assert!(controls(&[json!({})], 0, false).is_empty());
    }
}
