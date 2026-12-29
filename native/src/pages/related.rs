//! Public reading recommendations shared between articles and case studies.
use super::*;
use unicode_normalization::UnicodeNormalization;

struct Series {
    title: &'static str,
    project: Option<&'static str>,
    topics: &'static [&'static str],
    articles: &'static [&'static str],
}
const SERIES: &[Series] = &[
    Series {
        title: "Agent 架构与治理",
        project: Some("Mindstack"),
        topics: &["agent", "agents", "context engineering"],
        articles: &[
            "ai-agent-explained",
            "deep-dive-ai-agent-arch-20260521",
            "ai-coding-agent-infra-20260525",
            "ai-agent-five-plane-governance-architecture-20260612",
        ],
    },
    Series {
        title: "RAG 与长期记忆",
        project: Some("Mnemo"),
        topics: &["rag", "vector db", "knowledge-graph", "memory"],
        articles: &[
            "rag-deep-dive",
            "ai-agent-memory-knowledge-graphs-20260531",
            "context-engineering-ai-agents-20260610",
            "daily-learn-2026-10-09",
        ],
    },
    Series {
        title: "模型架构与工程",
        project: None,
        topics: &["transformer", "attention", "lora", "fine-tuning", "moe"],
        articles: &[
            "transformer-architecture",
            "moe-architecture-deep-dive-20260520",
            "llm-finetuning-guide",
            "flash-attention-deep-dive-20260520",
        ],
    },
];
fn normalize(s: &str) -> String {
    s.nfkc().collect::<String>().trim().to_lowercase()
}
fn tags(post: &Value) -> impl Iterator<Item = &str> {
    rows(&post["tags"]).iter().filter_map(Value::as_str)
}
fn matches(series: &Series, post: &Value) -> bool {
    series.articles.contains(&field(post, "slug"))
        || tags(post).any(|t| normalize(t) == normalize(&format!("系列：{}", series.title)))
}
fn reason(article: &Value, series: &[&Series], keywords: &[String]) -> (u8, String) {
    if let Some(s) = series.iter().find(|s| matches(s, article)) {
        return (0, format!("同系列 · {}", s.title));
    }
    let shared = tags(article)
        .filter(|t| keywords.contains(&normalize(t)))
        .take(2)
        .collect::<Vec<_>>();
    if !shared.is_empty() {
        return (1, format!("共同标签 · {}", shared.join("、")));
    }
    if let Some(s) = series
        .iter()
        .find(|s| tags(article).any(|t| s.topics.contains(&normalize(t).as_str())))
    {
        return (2, format!("相近主题 · {}", s.title));
    }
    (3, "最近更新".into())
}
pub(super) async fn related(pool: &PgPool, current: &Value, project: bool) -> Result<Markup> {
    let slug = field(current, "slug");
    let series = SERIES
        .iter()
        .filter(|s| {
            if project {
                s.project == Some(slug)
            } else {
                matches(s, current)
            }
        })
        .collect::<Vec<_>>();
    let keys = tags(current)
        .map(normalize)
        .filter(|t| {
            !project && !["ai", "llm", "llms", "自动发布", "ai技术精读"].contains(&t.as_str())
        })
        .collect::<Vec<_>>();
    let posts:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('slug',slug,'title',title,'excerpt',excerpt,'tags',tags) FROM posts WHERE published AND slug<>$1 ORDER BY COALESCE(updated_at,created_at) DESC,id DESC").bind(if project{""}else{slug}).fetch_all(pool).await?;
    let mut ranked = posts
        .iter()
        .filter(|p| {
            let s = field(p, "slug");
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
        })
        .map(|p| (reason(p, &series, &keys), p))
        .collect::<Vec<_>>();
    ranked.sort_by_key(|r| r.0.0);
    let links = if project || series.is_empty() {
        vec![]
    } else {
        let slugs = series.iter().filter_map(|s| s.project).collect::<Vec<_>>();
        sqlx::query_as::<_, (String, String)>(
            "SELECT slug,name FROM projects WHERE enabled AND slug=ANY($1) ORDER BY slug",
        )
        .bind(slugs)
        .fetch_all(pool)
        .await?
    };
    Ok(html! {@if !ranked.is_empty()||!links.is_empty(){
        section aria-label=(if project{"项目相关技术文章"}else{"相关推荐"}) class="my-12 border-t border-gray-100 pt-8"{
            h2 class="text-xl font-bold text-gray-900"{(if project{"技术决策与工程延伸"}else{"接下来读什么"})}
            p class="mt-2 text-sm leading-7 text-gray-600"{(if project{"以下文章提供相关架构、实践与评估思路；项目实际 Benchmarks 和实现进度以项目正文及证据为准。"}else{"按系列、标签和主题继续探索。推荐理由见每张卡片。"})}
            ul class="mt-5 grid gap-3 sm:grid-cols-2"{
                @for ((_,reason),post) in ranked.iter().take(5){
                    li{a href=(href(post)) class="block h-full rounded-xl border border-gray-200 p-4 hover:border-blue-400 focus-visible:outline focus-visible:outline-2 focus-visible:outline-blue-600"{
                        p class="text-xs font-semibold text-blue-700"{(reason)}
                        h3 class="mt-2 break-words font-semibold leading-7"{(field(post,"title"))}
                        p class="mt-2 line-clamp-2 text-sm leading-7 text-gray-600"{(field(post,"excerpt"))}
                    }}
                }
            }
            @if !links.is_empty(){nav aria-label="相关作品集" class="mt-5 flex flex-wrap gap-3"{
                @for (slug,name) in links{a href=(format!("/work/{}",segment(&slug))) class="rounded-lg border px-4 py-2 text-sm font-semibold text-blue-700 hover:border-blue-400 focus-visible:outline focus-visible:outline-2 focus-visible:outline-blue-600"{"工程案例 · "(name)}}
            }}
        }
    }})
}
#[test]
fn ordering() {
    let s = &SERIES[0];
    assert_eq!(reason(&json!({"slug":s.articles[0]}), &[s], &[]).0, 0);
    assert_eq!(
        reason(&json!({"tags":["Ｒust"]}), &[], &["rust".into()]).0,
        1
    );
    assert_eq!(reason(&json!({"tags":["agent"]}), &[s], &[]).0, 2);
    assert_eq!(reason(&json!({}), &[s], &[]).0, 3);
}
