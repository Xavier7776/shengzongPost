use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use std::collections::{HashMap, HashSet};
use tokio::time::sleep;
const SAVE_SKILLS: &str = "INSERT INTO skills(name,slug,description,chinese_summary,content,source_url,source_type,stars,tags,category,cover_image)
 SELECT name,slug,description,chinese_summary,content,source_url,source_type,stars,tags,category,cover_image FROM jsonb_populate_recordset(null::skills,$1)
 ON CONFLICT(source_url) DO UPDATE SET name=excluded.name,slug=excluded.slug,description=excluded.description,chinese_summary=excluded.chinese_summary,content=excluded.content,stars=excluded.stars,tags=excluded.tags,category=excluded.category,cover_image=excluded.cover_image,updated_at=NOW()";
const SAVE_TRENDING: &str = "INSERT INTO github_trending(repo_name,slug,full_name,description,html_url,stars,forks,language,owner_avatar,topics,period,stars_gained,rank,crawled_date)
 SELECT repo_name,slug,full_name,description,html_url,stars,forks,language,owner_avatar,topics,period,stars_gained,rank,crawled_date FROM jsonb_populate_recordset(null::github_trending,$1)
 ON CONFLICT(repo_name,period,crawled_date) DO UPDATE SET full_name=excluded.full_name,description=excluded.description,html_url=excluded.html_url,stars=excluded.stars,forks=excluded.forks,language=excluded.language,owner_avatar=excluded.owner_avatar,topics=excluded.topics,stars_gained=excluded.stars_gained,rank=excluded.rank,crawled_at=now()";
struct GitHub {
    client: reqwest::Client,
    token: Option<String>,
}
impl GitHub {
    async fn get(&self, path: &str, params: &[(&str, &str)]) -> Job<Value> {
        for attempt in 1..=4 {
            let mut req = self
                .client
                .get(format!("https://api.github.com{path}"))
                .query(params)
                .header("Accept", "application/vnd.github.v3+json");
            if let Some(token) = &self.token {
                req = req.bearer_auth(token)
            }
            let mut wait = 2 * attempt;
            if let Ok(r) = req.send().await {
                if r.status().is_success() {
                    return Ok(serde_json::from_slice(&r.bytes().await?)?);
                }
                if r.status() == reqwest::StatusCode::NOT_FOUND {
                    break;
                }
                if matches!(r.status().as_u16(), 403 | 429) {
                    let now = Utc::now().timestamp();
                    let reset = r
                        .headers()
                        .get("x-ratelimit-reset")
                        .and_then(|s| s.to_str().ok()?.parse::<i64>().ok())
                        .unwrap_or(now + 58);
                    wait = (reset - now + 2).max(5) as u64;
                }
            }
            if attempt < 4 {
                sleep(Duration::from_secs(wait)).await
            }
        }
        Err("GitHub 请求失败".into())
    }
    async fn search(&self, q: &str, n: &str) -> Job<Vec<Value>> {
        let result = self
            .get(
                "/search/repositories",
                &[
                    ("q", q),
                    ("sort", "stars"),
                    ("order", "desc"),
                    ("page", "1"),
                    ("per_page", n),
                ],
            )
            .await?;
        Ok(result["items"]
            .as_array()
            .ok_or("无效的 GitHub 搜索结果")?
            .clone())
    }
    async fn wait(&self) {
        sleep(Duration::from_secs(if self.token.is_some() {
            1
        } else {
            3
        }))
        .await
    }
}
fn repo_name(s: &str) -> bool {
    s.split_once('/').is_some_and(|(a, b)| {
        [a, b].iter().all(|v| {
            !matches!(*v, "" | "." | "..")
                && v.bytes()
                    .all(|x| x.is_ascii_alphanumeric() || b"._-".contains(&x))
        })
    })
}
fn slug(s: &str) -> String {
    s.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .chars()
        .take(200)
        .collect()
}
fn clean(s: &str) -> String {
    let text = s
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || "_ .,;:!?()（）【】《》-+".contains(*c))
        .collect::<String>();
    let a = regex_lite::Regex::new(",{2,}")
        .unwrap()
        .replace_all(&text, "，");
    regex_lite::Regex::new("[.]{2,}")
        .unwrap()
        .replace_all(&a, "。")
        .trim()
        .chars()
        .take(300)
        .collect()
}
fn summary(config: &Value, name: &str, desc: &str, category: &str, readme: &str) -> String {
    if let Some(s) = config["known"][name].as_str() {
        return s.into();
    }
    let label = match category {
        "coding" => "编程开发",
        "research" => "学术研究",
        "creative" => "创意设计",
        "automation" => "自动化",
        "productivity" => "效率工具",
        _ => "AI 工具",
    };
    let link = regex_lite::Regex::new(r"\[([^\]]+)\]\([^)]+\)").unwrap();
    let intro = readme
        .lines()
        .map(str::trim)
        .find(|s| {
            s.encode_utf16().count() > 20
                && !s.starts_with(['#', '<', '-', '*'])
                && !s.starts_with("![")
        })
        .map(|s| {
            link.replace_all(s, "$1")
                .chars()
                .take(200)
                .collect::<String>()
        })
        .unwrap_or_default();
    let features = readme
        .lines()
        .map(str::trim)
        .filter(|s| s.encode_utf16().count() > 10)
        .filter_map(|s| s.strip_prefix("- ").or_else(|| s.strip_prefix("* ")))
        .map(|s| link.replace_all(s, "$1").replace(['*', '_', '`'], ""))
        .filter(|s| (6..100).contains(&s.encode_utf16().count()))
        .take(5)
        .collect::<Vec<_>>();
    let d = clean(desc);
    let fallback = format!("一个{label}方向的开源项目");
    if !features.is_empty() {
        let lead = if !d.is_empty() {
            &d
        } else if !intro.is_empty() {
            &intro
        } else {
            &fallback
        };
        let extra = if features.len() > 3 {
            format!("还包含 {} 个其他特性。", features.len() - 3)
        } else {
            String::new()
        };
        return format!(
            "{lead}。主要特性包括：{}。{extra}",
            features[..3.min(features.len())].join("、")
        );
    }
    if intro.encode_utf16().count() > 30 {
        return format!("{}。{intro}", if d.is_empty() { fallback } else { d });
    }
    let lower = d.to_lowercase();
    let has = |keys: &[&str]| keys.iter().any(|k| lower.contains(k));
    if d.is_empty() {
        format!(
            "{fallback}，提供 AI 智能体相关资源与工具。该项目在 GitHub 上获得了广泛关注，适合开发者学习和使用。"
        )
    } else if has(&["curated list", "collection", "awesome"]) {
        format!("精心整理的{label}资源合集，{d}")
    } else if has(&["framework", "platform"]) {
        format!("{label}开发框架，{d}。提供完整的开发工具链和文档支持。")
    } else if has(&["tool", "utility", "sdk"]) {
        format!("{label}工具库，{d}。帮助开发者提高效率，简化开发流程。")
    } else if has(&["agent", "bot", "assistant"]) {
        format!("AI 智能体项目，{d}。支持多种 LLM 后端，可扩展性强。")
    } else if has(&["research", "paper", "survey"]) {
        format!("学术研究资源，{d}。包含论文、数据集和实验代码。")
    } else if has(&["automation", "workflow", "pipeline"]) {
        format!("自动化工作流工具，{d}。支持可视化编排和定时执行。")
    } else if has(&["code", "coding", "programming"]) {
        format!("编程开发辅助工具，{d}。集成主流 IDE 和编辑器。")
    } else {
        format!("{label}项目 — {d}")
    }
}
fn words(v: &Value) -> impl Iterator<Item = &str> {
    rows(v).iter().filter_map(Value::as_str)
}
fn skill(config: &Value, r: &Value, readme: &str, slugs: &mut HashSet<String>) -> Value {
    let name = field(r, "name");
    let desc = field(r, "description");
    let full = format!("{name} {desc} {readme}").to_lowercase();
    let category = rows(&config["categories"])
        .iter()
        .find(|a| words(&a[1]).any(|w| full.contains(w)))
        .and_then(|a| a[0].as_str())
        .unwrap_or("other");
    let tags = [
        "agent",
        "llm",
        "gpt",
        "openai",
        "claude",
        "gemini",
        "langchain",
        "autogen",
        "crewai",
        "tool",
        "rag",
    ]
    .into_iter()
    .filter(|w| full.contains(w))
    .collect::<Vec<_>>();
    let mut id = slug(name);
    if !slugs.insert(id.clone()) {
        id = format!("{id}-by-{}", slug(field(&r["owner"], "login")));
        slugs.insert(id.clone());
    }
    let description = clean(desc);
    json!({"name":name,"slug":id,"description":description,"chinese_summary":summary(config,name,&description,category,readme),"content":readme.chars().take(5000).collect::<String>(),"source_url":r["html_url"],"source_type":"github","stars":r["stargazers_count"].as_i64().unwrap_or_default(),"tags":tags,"category":category,"cover_image":r["owner"]["avatar_url"]})
}
async fn skills(db: &PgPool, api: &GitHub) -> Job<Value> {
    let config: Value = serde_json::from_str(include_str!("skills.json"))?;
    let mut seen = HashSet::new();
    let mut slugs = HashSet::new();
    let mut items = vec![];
    'queries: for term in words(&config["queries"]) {
        for r in api.search(&format!("{term} in:name"), "10").await? {
            let full = field(&r, "full_name");
            if !repo_name(full)
                || words(&config["exclude"]).any(|p| field(&r, "name").to_lowercase().contains(p))
                || !seen.insert(field(&r, "html_url").to_owned())
            {
                continue;
            }
            let v = api
                .get(&format!("/repos/{full}/readme"), &[])
                .await
                .unwrap_or_default();
            let content = STANDARD
                .decode(field(&v, "content").replace(['\n', '\r'], ""))
                .unwrap_or_default();
            items.push(skill(
                &config,
                &r,
                &String::from_utf8_lossy(&content),
                &mut slugs,
            ));
            if items.len() == 9 {
                break 'queries;
            }
        }
    }
    let n = sqlx::query(SAVE_SKILLS)
        .bind(json!(items))
        .execute(db)
        .await?
        .rows_affected();
    Ok(json!({"saved":n}))
}
fn ranked(repos: Vec<Value>, period: &str, prev: &HashMap<String, i64>) -> Vec<Value> {
    let mut seen = HashSet::new();
    let mut result = vec![];
    for r in repos {
        let name = field(&r, "full_name");
        if !repo_name(name) || !seen.insert(name.to_owned()) {
            continue;
        }
        let stars = r["stargazers_count"].as_i64().unwrap_or(0);
        let delta = prev
            .get(name)
            .filter(|&&n| n != 0 && period == "growth")
            .map_or(0, |n| stars - n);
        result.push(json!({"repo_name":name,"full_name":name,"slug":slug(name),"description":r["description"],"html_url":r["html_url"],"stars":stars,"forks":r["forks_count"],"language":r["language"],"owner_avatar":r["owner"]["avatar_url"],"topics":rows(&r["topics"]),"period":period,"stars_gained":delta,"crawled_date":Utc::now().date_naive().to_string()}));
    }
    if period == "growth" {
        result.sort_by_key(|r| std::cmp::Reverse(r["stars_gained"].as_i64()))
    }
    for (i, r) in result.iter_mut().enumerate() {
        r["rank"] = json!(i + 1)
    }
    result
}
async fn trending(db: &PgPool, api: &GitHub) -> Job<Value> {
    let mut prev = HashMap::new();
    for (k,n) in sqlx::query_as::<_,(String,i64)>("SELECT repo_name,stars::bigint FROM github_trending WHERE period IN ('daily','weekly') ORDER BY crawled_at DESC LIMIT 200").fetch_all(db).await?{prev.entry(k).or_insert(n);}
    let mut totals = json!({});
    for (period, days) in [("daily", 1), ("weekly", 7), ("growth", 7)] {
        let mut repos = vec![];
        if period == "growth" {
            let names=sqlx::query_scalar::<_,String>("SELECT repo_name FROM github_trending WHERE period IN ('daily','weekly') AND crawled_at>NOW()-INTERVAL '7 days' GROUP BY repo_name ORDER BY max(crawled_at) DESC, min(rank),repo_name LIMIT 30").fetch_all(db).await?;
            for name in names {
                if repo_name(&name) {
                    if let Ok(v) = api.get(&format!("/repos/{name}"), &[]).await {
                        repos.push(v)
                    }
                    api.wait().await;
                }
            }
        }
        if repos.is_empty() {
            let from = Utc::now().date_naive() - chrono::Duration::days(days);
            repos = api.search(&format!("created:>{from}"), "30").await?;
            api.wait().await
        }
        let items = ranked(repos, period, &prev);
        totals[period] = json!(items.len());
        sqlx::query(SAVE_TRENDING)
            .bind(json!(items))
            .execute(db)
            .await?;
    }
    totals["removed"] = json!(
        sqlx::query("DELETE FROM github_trending WHERE crawled_at<NOW()-INTERVAL '30 days'")
            .execute(db)
            .await?
            .rows_affected()
    );
    Ok(totals)
}
pub(super) async fn execute(cmd: &str) -> Job<Value> {
    let api = GitHub {
        token: setting("GITHUB_TOKEN"),
        client: reqwest::Client::builder()
            .timeout(Duration::from_secs(45))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(if cmd == "crawl:skills" {
                "MindStack-Skills-Crawler"
            } else {
                "MindStack-Trending-Crawler"
            })
            .build()?,
    };
    let db = pool().await?;
    if cmd == "crawl:skills" {
        skills(&db, &api).await
    } else {
        trending(&db, &api).await
    }
}
#[test]
fn skill_and_trending() {
    let cfg: Value = serde_json::from_str(include_str!("skills.json")).unwrap();
    let r = json!({"owner":{"login":"team"},"full_name":"team/Tool","name":"Tool","description":"agent workflow","stargazers_count":19});
    let mut slugs = HashSet::new();
    let v = skill(&cfg, &r, "- a feature for users", &mut slugs);
    assert_eq!(v["category"], "automation");
    assert!(field(&v, "chinese_summary").contains("a feature"));
    assert_eq!(skill(&cfg, &r, "", &mut slugs)["slug"], "tool-by-team");
    let list = ranked(
        vec![r.clone(), r],
        "growth",
        &HashMap::from([("team/Tool".to_string(), 12)]),
    );
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["stars_gained"], 7);
}

#[tokio::test]
#[ignore = "requires a disposable PostgreSQL schema"]
async fn imports_upsert_by_source_and_day() -> Job<()> {
    let db = super::fixtures(&["skills", "github_trending"]).await?;
    let mut c = db.acquire().await?;
    let config: Value = serde_json::from_str(include_str!("skills.json"))?;
    let mut r = json!({"owner":{"login":"team"},"full_name":"team/Tool","name":"Tool","description":"agent workflow","html_url":"https://github.com/team/Tool","forks_count":2,"topics":["workflow"]});
    for n in [19, 21] {
        r["stargazers_count"] = json!(n);
        let v = skill(&config, &r, "- a feature for users", &mut HashSet::new());
        sqlx::query(SAVE_SKILLS)
            .bind(json!([v]))
            .execute(&mut *c)
            .await?;
        let items = ranked(vec![r.clone()], "daily", &HashMap::new());
        sqlx::query(SAVE_TRENDING)
            .bind(json!(items))
            .execute(&mut *c)
            .await?;
    }
    for table in ["skills", "github_trending"] {
        let values: Vec<i64> = sqlx::query_scalar(&format!("SELECT stars::bigint FROM {table}"))
            .fetch_all(&mut *c)
            .await?;
        assert_eq!(values, vec![21]);
    }
    Ok(())
}
