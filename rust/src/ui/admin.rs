//! This module runs after the host checks the dashboard session. Only the
//! public study shell may be prepared in full by a dashboard shortcut.
use super::*;
const NEUTRAL: &str = "flex items-center gap-2 bg-gray-100 hover:bg-gray-200 text-gray-700 text-sm font-bold px-5 py-2.5 rounded-xl transition-colors";
const PRIMARY: &str = "flex items-center gap-2 bg-blue-600 hover:bg-blue-700 text-white text-sm font-bold px-5 py-2.5 rounded-xl transition-colors";

fn shortcut(href: &str, icon: &str, caption: &str, count: Option<u64>) -> Node {
    let mut children = vec![];
    if !icon.is_empty() {
        children.push(slot(icon))
    }
    children.push(text(caption));
    let mut css = if href == "/admin/new" {
        PRIMARY
    } else {
        NEUTRAL
    }
    .to_owned();
    if let Some(n) = count {
        css = format!("relative {css}");
        if n > 0 {
            let color = if icon == "reviews" {
                "bg-amber-500"
            } else {
                "bg-red-500"
            };
            children.push(label("span",&format!("absolute -top-1.5 -right-1.5 min-w-[18px] h-[18px] {color} text-white text-[10px] font-black rounded-full flex items-center justify-center px-1"),&n.to_string()))
        }
    }
    element(
        if href == "/study" { "link" } else { "route" },
        json!({"href":href,"className":css}),
        children,
    )
}
pub fn render(s: &Value) -> Reply {
    let title = element(
        "h1",
        json!({"className":"text-xl font-black tracking-tighter text-gray-900"}),
        vec![
            text("ARC"),
            label("span", "text-blue-600", "."),
            text(" 管理后台"),
        ],
    );
    let total = element(
        "p",
        json!({"className":"text-xs text-gray-400 mt-0.5"}),
        vec![text(&s["count"].to_string()), text(" 篇文章")],
    );
    let links = block(
        "flex items-center gap-3 flex-wrap",
        vec![
            shortcut("/admin/reviews", "reviews", "编辑审核", s["edits"].as_u64()),
            shortcut(
                "/admin/comments",
                "comments",
                "评论审核",
                s["comments"].as_u64(),
            ),
            shortcut("/admin/slides", "layers", "轮播管理", None),
            shortcut("/admin/gallery", "", "Gallery 管理", None),
            shortcut("/admin/shop", "shop", "商城管理", None),
            shortcut("/admin/projects", "projects", "个人项目", None),
            shortcut("/admin/post-images", "images", "博文插图", None),
            shortcut("/admin/learn", "learn", "精读发布检查", None),
            shortcut("/study", "study", "学习记录", None),
            shortcut("/admin/analytics", "charts", "数据分析", None),
            shortcut("/admin/new", "new", "新建文章", None),
        ],
    );
    let header = element(
        "header",
        json!({"className":"bg-white border-b border-gray-100 px-8 py-5 flex items-center justify-between"}),
        vec![element("div", json!({}), vec![title, total]), links],
    );
    tree(vec![block(
        "min-h-screen bg-[#FAFAF8]",
        vec![header, slot("posts")],
    )])
}

// Treat 'from' as a closed set. Arbitrary URLs and repeated parameters are
// never passed through to the authentication provider.
pub fn entry(from: &Value) -> Reply {
    let prompt = "使用 GitHub 账号登录";
    let (title, description, url) = match from.as_str() {
        Some("notes") => (
            "登录知屿笔记",
            "使用管理员的 GitHub 账号登录，继续整理私人笔记。",
            "/notes",
        ),
        Some("study") => (
            "登录知屿学习工作台",
            "使用管理员的 GitHub 账号登录，继续使用学习计划、笔记和题库。",
            "/study",
        ),
        Some("questions") => ("登录题屿 · 我的题库", prompt, "/study/questions"),
        Some("experiments") => (
            "登录题屿 · 实验结果对比",
            prompt,
            "/study/questions/experiments",
        ),
        _ => ("MindStack 管理后台", prompt, "/"),
    };
    Ok(json!({"title":title,"description":description,"callbackUrl":url}))
}

pub fn login(s: &Value) -> Reply {
    let mut contents = vec![
        label(
            "h1",
            "text-2xl font-black tracking-tighter text-gray-900 mb-2",
            s["title"].as_str().unwrap_or_default(),
        ),
        label(
            "p",
            "text-gray-600 text-sm mb-10",
            s["description"].as_str().unwrap_or_default(),
        ),
        slot("signIn"),
    ];
    if s["dev"] == true && s["callbackUrl"] == "/" {
        contents.push(block(
            "mt-6",
            vec![
                block(
                    "flex items-center gap-3 mb-4",
                    vec![
                        block("flex-1 h-px bg-gray-100", vec![]),
                        label(
                            "span",
                            "text-[10px] font-black uppercase tracking-widest text-gray-300",
                            "本地开发",
                        ),
                        block("flex-1 h-px bg-gray-100", vec![]),
                    ],
                ),
                slot("bypass"),
                label(
                    "p",
                    "text-[10px] text-gray-300 text-center mt-3",
                    "上线后此按钮自动消失",
                ),
            ],
        ))
    }
    tree(vec![block(
        "min-h-screen bg-[#FAFAF8] flex items-center justify-center",
        vec![block(
            "w-full max-w-sm px-8 py-12 bg-white rounded-3xl border border-gray-100 shadow-xl shadow-gray-100/80",
            contents,
        )],
    )])
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_study_shortcut_prepares_the_static_shell() {
        let page = render(&json!({"count":10,"edits":1,"comments":3})).unwrap();
        let links = page[0]["children"][0]["children"][1]["children"]
            .as_array()
            .unwrap();
        assert_eq!(links.len(), 11);
        for a in links {
            assert_eq!(a["tag"] == "link", a["props"]["href"] == "/study");
        }
    }
    #[test]
    fn repeated_or_external_destinations_return_home() {
        for d in [
            json!(["study", "notes"]),
            json!("https://example.com"),
            Value::Null,
        ] {
            assert_eq!(entry(&d).unwrap()["callbackUrl"], "/")
        }
    }
}
