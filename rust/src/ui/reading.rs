//! Homepage and article views. Slots preserve React's streaming boundaries.
use super::*;

pub fn home() -> Reply {
    let exams = element(
        "route",
        json!({"href":"/exams","className":"flex items-center justify-between gap-4 rounded-2xl bg-emerald-950 px-6 py-5 text-white hover:bg-emerald-900"}),
        vec![
            element(
                "span",
                json!({}),
                vec![
                    label("strong", "mr-4 text-xl", "考证练习室"),
                    label(
                        "span",
                        "mt-1 block text-sm text-emerald-100 sm:inline",
                        "8 科免费试做 · AI 论文诊断 · 自定义题库生成",
                    ),
                ],
            ),
            slot("arrow"),
        ],
    );
    tree(vec![element(
        "div",
        json!({}),
        vec![
            slot("hero"),
            block("mx-auto max-w-6xl px-6 pt-8", vec![exams]),
            slot("blog"),
            slot("skills"),
        ],
    )])
}

pub fn section(s: &Value) -> Reply {
    let skills = s["kind"] == "skills";
    let (href, empty) = if skills {
        ("/skills", "暂无 Skills")
    } else {
        ("/blog", "暂无文章")
    };
    let all = element(
        "route",
        json!({"href":href,"aria-label":format!("查看全部{}",s["title"].as_str().unwrap_or_default()),"className":"group inline-flex min-h-11 shrink-0 items-center font-bold text-blue-600 hover:text-blue-700"}),
        vec![text("查看全部"), slot("arrow")],
    );
    let contents = vec![
        block(
            "mb-6 flex items-center justify-between gap-4 md:mb-16",
            vec![slot("heading"), all],
        ),
        if s["empty"] == true {
            label("p", "text-gray-300 text-lg", empty)
        } else {
            block("grid grid-cols-1 md:grid-cols-2 gap-6", vec![slot("cards")])
        },
    ];
    if !skills {
        return tree(vec![element(
            "section",
            json!({"className":"max-w-6xl mx-auto px-6 py-10 md:py-32"}),
            contents,
        )]);
    }
    let mut layers = vec![];
    if s["loading"] != true {
        layers.push(block(
            "absolute top-0 left-0 w-full h-full bg-blue-600/3 blur-[160px] pointer-events-none",
            vec![],
        ));
    }
    layers.push(block("max-w-6xl mx-auto px-6 relative z-10", contents));
    tree(vec![element(
        "section",
        json!({"className":"bg-gray-50 py-10 md:py-32 relative overflow-hidden border-t border-gray-100"}),
        layers,
    )])
}

pub fn reader(s: &Value) -> Reply {
    let learn = s["learn"] == true;
    let category = if learn {
        "技术精读"
    } else {
        s["tag"]
            .as_str()
            .filter(|t| !t.is_empty())
            .unwrap_or("技术随笔")
    };
    let crumb = element(
        "nav",
        json!({"className":"reader-breadcrumb","aria-label":"文章位置"}),
        vec![
            element("route", json!({"href":"/blog"}), vec![text("博客")]),
            slot("arrow"),
            element("span", json!({}), vec![text(category)]),
        ],
    );
    let article = element(
        "article",
        json!({"className":if learn {"technical-reader-article is-learn"} else {"technical-reader-article"}}),
        vec![slot("header"), slot("content")],
    );
    let correction = element(
        "p",
        json!({"className":"reader-correction"}),
        vec![
            element(
                "a",
                json!({"href":s["correction"]}),
                vec![text("发现错误 / 提交勘误")],
            ),
            element(
                "span",
                json!({}),
                vec![text("请注明段落、问题和原始依据。")],
            ),
        ],
    );
    let column = element(
        "div",
        json!({"className":"reader-article-column","id":"blog-reader-root"}),
        vec![crumb, article, slot("discussion"), correction],
    );
    tree(vec![block(
        "technical-reader-page",
        vec![
            slot("toc"),
            block("technical-reader-layout", vec![column, slot("sources")]),
        ],
    )])
}

fn title_words(segments: &Value) -> Vec<Node> {
    let mut words = Vec::<String>::new();
    for word in segments
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if word.chars().all(|c| "，。、！？：；）】”’".contains(c))
            && let Some(last) = words.last_mut()
        {
            last.push_str(word);
        } else {
            words.push(word.into());
        }
    }
    words
        .into_iter()
        .map(|word| {
            if word.trim().is_empty() {
                text(&word)
            } else {
                label("span", "reader-title-word", &word)
            }
        })
        .collect()
}

fn hidden(css: &str, word: &str) -> Node {
    element(
        "span",
        json!({"className":css,"aria-hidden":"true"}),
        vec![text(word)],
    )
}
fn day(s: &Value) -> &str {
    s.as_str()
        .and_then(|v| v.get(..10))
        .or(s.as_str())
        .unwrap_or_default()
}
pub fn header(s: &Value) -> Reply {
    let heading = element(
        "h1",
        json!({"className":"reader-title learn-post-title","aria-label":s["title"]}),
        title_words(&s["words"]),
    );
    let name = s["author"]
        .as_str()
        .filter(|n| !n.is_empty())
        .unwrap_or("MindStack");
    let author = match s["id"].as_i64().filter(|id| *id != 0) {
        Some(id) => element(
            "route",
            json!({"href":format!("/profile/{id}"),"className":"reader-author-name"}),
            vec![text(name)],
        ),
        None => label("span", "reader-author-name", name),
    };
    let mut meta = vec![
        hidden(
            "reader-author-initial",
            &name.chars().take(1).collect::<String>(),
        ),
        author,
        hidden("reader-meta-dot", "·"),
        element(
            "time",
            json!({"dateTime":s["created"]}),
            vec![text(day(&s["created"]))],
        ),
        hidden("reader-meta-dot", "·"),
        element(
            "span",
            json!({}),
            vec![text(&format!("预计阅读 {} 分钟", s["minutes"]))],
        ),
    ];
    if let Some(n) = s["practiceMinutes"].as_u64().filter(|&n| n > 0) {
        meta.push(label(
            "span",
            "reader-practice-time",
            &format!("动手练习约 {n} 分钟"),
        ))
    }
    meta.push(label(
        "span",
        "sr-only",
        &format!("约 {} 字", s["totalWords"]),
    ));
    let mut contents = vec![
        heading,
        block(
            "reader-meta-row",
            vec![
                block("reader-byline", meta),
                block(
                    "reader-header-actions",
                    vec![slot("actions"), slot("toolbar")],
                ),
            ],
        ),
    ];
    if let Some(excerpt) = s["excerpt"].as_str().filter(|v| !v.is_empty()) {
        contents.push(label("p", "reader-abstract", excerpt));
    }
    tree(vec![element(
        "header",
        json!({"className":"reader-header"}),
        contents,
    )])
}

pub fn discussion() -> Reply {
    tree(vec![
        slot("tracker"),
        block(
            "mt-16 pt-8 border-t border-gray-100",
            vec![slot("actions"), slot("share")],
        ),
        slot("navigation"),
        slot("related"),
        block("mt-16", vec![slot("comments")]),
    ])
}

fn neighbor(post: &Value, prev: bool) -> Node {
    let Some(slug) = post["slug"].as_str() else {
        return element("div", json!({}), vec![]);
    };
    let mut css = String::from(
        "group flex items-start gap-3 p-5 rounded-2xl border border-gray-100 hover:border-gray-200 hover:shadow-md transition-all duration-300",
    );
    if !prev {
        css.push_str(" md:flex-row-reverse md:text-right")
    }
    let detail = block(
        if prev { "min-w-0 text-left" } else { "min-w-0" },
        vec![
            label(
                "p",
                "text-[10px] font-bold uppercase tracking-widest text-gray-400 mb-1",
                if prev { "上一篇" } else { "下一篇" },
            ),
            label(
                "p",
                "text-sm font-bold text-gray-900 group-hover:text-blue-600 transition-colors truncate",
                post["title"].as_str().unwrap_or_default(),
            ),
            label(
                "time",
                "text-xs text-gray-400 font-mono mt-1 block",
                day(&post["created_at"]),
            ),
        ],
    );
    element(
        "route",
        json!({"href":format!("/blog/{slug}"),"className":css}),
        vec![slot(if prev { "left" } else { "right" }), detail],
    )
}
pub fn adjacent(s: &Value) -> Reply {
    if s["prev"].is_null() && s["next"].is_null() {
        return tree(vec![]);
    }
    tree(vec![block(
        "grid grid-cols-1 md:grid-cols-2 gap-4 my-16 pt-8 border-t border-gray-100",
        vec![neighbor(&s["prev"], true), neighbor(&s["next"], false)],
    )])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn title_keeps_spaces_and_punctuation() {
        let v = tree(title_words(&json!(["你好", "，", " ", "Rust", "！"]))).unwrap();
        assert_eq!(v[0]["children"][0], "你好，");
        assert_eq!(v[1], " ");
        assert_eq!(v[2]["children"][0], "Rust！");
    }
    #[test]
    fn empty_and_single_direction() {
        assert_eq!(adjacent(&json!({})).unwrap(), json!([]));
        let v = adjacent(&json!({"next":{"slug":"abc","title":"<img />"}})).unwrap();
        assert_eq!(v[0]["children"][0]["tag"], "div");
        assert_eq!(v[0]["children"][1]["props"]["href"], "/blog/abc");
    }
}
