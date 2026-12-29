use crate::*;
use axum::extract::{Path as Param, RawQuery, State};
use maud::html;

pub fn params(raw: Option<String>) -> Value {
    let mut out = serde_json::Map::new();
    for (k, v) in url::form_urlencoded::parse(raw.as_deref().unwrap_or("").as_bytes()) {
        out.entry(k.into_owned())
            .or_insert_with(|| Value::String(v.into_owned()));
    }
    Value::Object(out)
}
pub async fn search(State(pool): State<PgPool>, RawQuery(q): RawQuery) -> Result<Json<Value>> {
    data::search(&pool, &params(q)).await.map(Json)
}

fn response(v: Value) -> Response {
    let status = v["status"]
        .as_u64()
        .and_then(|n| StatusCode::from_u16(n as u16).ok())
        .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    (status, Json(v["body"].clone())).into_response()
}

// Operation names are selected by static route bindings, never by a query
// parameter. These GET handlers have no authenticated actor or write capabilities.
async fn handle(pool: PgPool, op: &str, query: Value, path: Value) -> Result<Response> {
    let plan = run("api.begin", &json!({"op":op,"query":query,"params":path}))?;
    if plan.get("status").is_some() {
        return Ok(response(plan));
    }
    let mut values = vec![];
    for call in rows(&plan["calls"]) {
        let args = &call[1];
        let value = match call[0].as_str().unwrap_or_default() {
            "getApprovedComments" => {
                data::comments(&pool, args[0].as_str().unwrap_or_default()).await?
            }
            "getAllPosts" => Value::Array(data::posts(&pool, None, None, 0, false).await?),
            "getPostsPaginated" => {
                json!({"posts":data::posts(&pool,None,args[1].as_i64(),0,false).await?})
            }
            "getTrending" => {
                let items = data::rankings(
                    &pool,
                    args[0].as_str().unwrap_or("daily"),
                    args[1].as_i64().unwrap_or(30),
                )
                .await?;
                json!({"trending":items,"crawledAt":items.first().map(|t|&t["crawled_at"])})
            }
            "getGrowthRanking" => {
                Value::Array(data::rankings(&pool, "growth", args[0].as_i64().unwrap_or(30)).await?)
            }
            "getTrendingLanguages" => {
                data::languages(&pool, args[0].as_str().unwrap_or("daily")).await?
            }
            "getSkillBySlug" => {
                sqlx::query_scalar("SELECT to_jsonb(s) FROM skills s WHERE slug=$1")
                    .bind(args[0].as_str())
                    .fetch_optional(&pool)
                    .await?
                    .unwrap_or(Value::Null)
            }
            "getSkills" => data::skills(&pool, &args[0]).await?,
            name => data::list(&pool, name).await?,
        };
        if plan["passthrough"] == true {
            return Ok(Json(value).into_response());
        }
        values.push(value);
    }
    Ok(response(run(
        "api.finish",
        &json!({"op":op,"values":values,"context":plan["context"]}),
    )?))
}
macro_rules! route {
    ($name:ident, $op:literal) => {
        pub async fn $name(State(pool): State<PgPool>, RawQuery(q): RawQuery) -> Result<Response> {
            handle(pool, $op, params(q), Value::Null).await
        }
    };
}
route!(trending, "trending");
route!(posts, "posts.list");
route!(skills, "skills.list");
route!(comments, "comment.list");
route!(gallery, "content.gallery");
pub async fn skill(State(pool): State<PgPool>, Param(slug): Param<String>) -> Result<Response> {
    handle(pool, "skills.detail", Value::Null, json!({"slug":slug})).await
}

pub(crate) fn base() -> String {
    env::var("MINDSTACK_ORIGIN")
        .or_else(|_| env::var("NEXT_PUBLIC_SITE_URL"))
        .unwrap_or_else(|_| "https://www.zshengzong.top".into())
        .trim_end_matches('/')
        .to_string()
}
fn link(p: &Value) -> String {
    format!("{}/blog/{}", base(), layout::segment(field(p, "slug")))
}
const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>"#;
pub async fn feed(State(pool): State<PgPool>) -> Result<Response> {
    let posts=sqlx::query_scalar::<_,Value>("SELECT to_jsonb(t) FROM (SELECT title,slug,excerpt,created_at,COALESCE(updated_at,created_at) AS modified FROM posts WHERE published ORDER BY created_at DESC) t").fetch_all(&pool).await?;
    let latest = posts
        .iter()
        .filter_map(|p| chrono::DateTime::parse_from_rfc3339(field(p, "modified")).ok())
        .max();
    let xml = html! {
        (maud::PreEscaped(XML))
        rss version="2.0" xmlns:atom="http://www.w3.org/2005/Atom" { channel {
            title { "MindStack" } link { (base()) } description { "以严谨的美学标准构建数字化体验 — 思考、技术与创作" }
            language {"zh-CN"}
            @if let Some(last)=latest{lastBuildDate{(last.to_rfc2822())}}
            atom:link href=(format!("{}/feed.xml",base())) rel="self" type="application/rss+xml" {}
            @for p in posts {
                item {title {(field(&p,"title"))} link {(link(&p))} guid isPermaLink="true" {(link(&p))} description {(field(&p,"excerpt"))}
                    @if let Ok(dt)=chrono::DateTime::parse_from_rfc3339(field(&p,"created_at")){pubDate {(dt.to_rfc2822())}}
                }
            }
        }}
    };
    Ok((
        [(header::CONTENT_TYPE, "application/rss+xml; charset=utf-8")],
        xml.into_string(),
    )
        .into_response())
}
pub async fn sitemap(State(pool): State<PgPool>) -> Result<Response> {
    let items=sqlx::query_scalar::<_,Value>("SELECT to_jsonb(i) FROM (
        SELECT 'blog' AS kind,slug,coalesce(updated_at,created_at) AS modified FROM posts WHERE published
        UNION ALL SELECT 'work',slug,coalesce(updated_at,created_at) FROM projects WHERE enabled
        UNION ALL (SELECT 'skills',slug,updated_at FROM skills ORDER BY stars DESC LIMIT 200)
        ) i ORDER BY modified DESC").fetch_all(&pool).await?;
    let xml = html! {
        (maud::PreEscaped(XML))
        urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"{
            @for (path,freq,rank) in [("","weekly","1"),("/blog","weekly","0.9"),("/skills","daily","0.9"),("/work","monthly","0.8"),("/gallery","monthly","0.8"),("/projects","monthly","0.7"),("/shop","weekly","0.6"),("/exams","monthly","0.9"),("/exams/builder","monthly","0.8"),("/exams/training","monthly","0.8"),("/exams/essay","monthly","0.8")]{
                url{loc{(base())(path)}changefreq{(freq)}priority{(rank)}}
            }
            @for item in exams::CATALOG.iter(){url{loc{(base())"/exams/"(layout::segment(field(item,"id")))}changefreq{"monthly"}priority{"0.8"}}}
            @for item in items{
                url{
                    loc{(base())"/"(field(&item,"kind"))"/"(layout::segment(field(&item,"slug")))}
                    @if let Some(date)=item["modified"].as_str(){lastmod{(date)}}
                    changefreq{(if item["kind"]=="skills"{"weekly"}else{"monthly"})}
                    priority{(if item["kind"]=="skills"{"0.7"}else{"0.8"})}
                }
            }
        }
    };
    Ok((
        [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
        xml.into_string(),
    )
        .into_response())
}
pub async fn robots() -> String {
    format!(
        "User-agent: *\nAllow: /\nDisallow: /admin\nDisallow: /study\nDisallow: /dashboard\nDisallow: /api/\nDisallow: /profile\nDisallow: /notifications\nDisallow: /login\nDisallow: /register\nDisallow: /verify\n\nSitemap: {}/sitemap.xml\n",
        base()
    )
}
