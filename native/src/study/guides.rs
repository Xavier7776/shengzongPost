use super::*;

static GUIDES: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../assets/project-guides.json")).unwrap()
});

pub(super) fn has(id: &str) -> bool {
    GUIDES[id].is_object()
}

pub(super) fn render(id: &str) -> Markup {
    let guide = &GUIDES[id];
    html! {
        @if guide.is_object() {
            div data-guide=(id) {
                p tabindex="-1" data-question {(field(guide,"scenario"))}
                p {(field(guide,"lesson"))}
                pre {(field(guide,"example"))}
                strong {"动手练习"}
                ol {
                    @for step in rows(&guide["steps"]) {
                        li {(step.as_str().unwrap_or_default())}
                    }
                }
                @if let Some(code) = guide["code"].as_str() {
                    details {
                        summary {"查看 Java 17 示例 · TimeoutDemo.java"}
                        pre {(code)}
                    }
                }
                strong {"验收标准"}
                p {(field(guide,"check"))}
                strong {"面试追问"}
                p {(field(guide,"question"))}
            }
        }
    }
}

pub(super) fn library(selected: &str) -> Markup {
    html! {
        details data-guides open[has(selected)] {
            summary {"项目实践 · 全部案例"}
            @for task in rows(&COURSE["catalog"]).iter().filter(|u|has(field(u,"id"))) {
                @let id = field(task,"id");
                details open[selected==id] id=(id) {
                    summary {(field(task,"title"))}
                    (render(id))
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_project_has_a_guide_before_and_after_completion() {
        let projects = rows(&COURSE["catalog"])
            .iter()
            .filter(|t| t["track"] == "project")
            .collect::<Vec<_>>();
        assert_eq!(projects.len(), 12);
        for task in projects {
            let id = field(task, "id");
            let guide = &GUIDES[id];
            for key in ["scenario", "lesson", "example", "check", "question"] {
                assert!(!field(guide, key).trim().is_empty(), "{id} {key}");
            }
            assert_eq!(rows(&guide["steps"]).len(), 3);
            for early in [false, true] {
                let editor = forms::record(0, task, "2026-12-31", early).into_string();
                assert!(editor.contains(field(guide, "scenario")));
                assert!(
                    editor.contains("实践记录")
                        && editor.contains("验收标准")
                        && editor.contains("面试追问")
                );
            }
            let completed = quiz::feedback(
                &json!({}),
                &json!({"title":task["title"],"note":"test <test>"}),
            )
            .into_string();
            assert!(
                completed.contains(field(guide, "scenario"))
                    && completed.contains("test &lt;test&gt;")
            );
        }
        let menu = library("project-6").into_string();
        assert!(
            menu.contains("class TimeoutDemo")
                && menu.contains("<details data-guides open>")
                && menu.contains(r#"<details open id="project-6">"#)
        );
        assert!(!library("project-99").into_string().contains(" open"));
    }
}
