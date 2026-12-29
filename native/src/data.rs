//! Queries for the public site. Always select published rows in SQL, including
//! counts, comments, adjacent posts and the search index.
use crate::*;
use sqlx::Row;

pub fn stats(post: &Value) -> Result<Value> {
    let slug = field(post, "slug");
    let lesson = slug
        .strip_prefix("daily-learn-")
        .is_some_and(|date| chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok());
    run(
        "blog.stats",
        &json!({"lesson":lesson,"content":post["content"]}),
    )
}

pub async fn posts(
    pool: &PgPool,
    tag: Option<&str>,
    limit: Option<i64>,
    offset: i64,
    ranked: bool,
) -> Result<Vec<Value>> {
    let mut items=sqlx::query_scalar::<_,Value>(r#"
        SELECT to_jsonb(post) FROM (
          SELECT p.id,p.slug,p.title,p.excerpt,p.tags,p.published,p.created_at,p.updated_at,p.cover_image,
                 p.author_id,u.name AS author_name,u.avatar AS author_avatar,
                 CASE WHEN $2::bigint IS NOT NULL THEN p.content END AS content
          FROM posts p LEFT JOIN users u ON u.id=p.author_id
          WHERE p.published AND ($1::text IS NULL OR $1=ANY(p.tags))
            AND (NOT $4::boolean OR p.view_count>0)
          ORDER BY CASE WHEN $4 THEN p.view_count END DESC,p.created_at DESC,p.id DESC
          LIMIT $2 OFFSET $3
        ) post"#).bind(tag).bind(limit).bind(offset).bind(ranked).fetch_all(pool).await?;
    for p in &mut items {
        if limit.is_some() {
            p["readingMinutes"] = stats(p)?["minutes"].take();
        }
        if let Some(obj) = p.as_object_mut() {
            obj.remove("content");
        }
    }
    Ok(items)
}

pub async fn tags(pool: &PgPool) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar(
        "SELECT to_jsonb(c) FROM (SELECT t.tag,COUNT(DISTINCT p.id)::int AS count
        FROM posts p CROSS JOIN LATERAL unnest(p.tags) AS t(tag)
        WHERE p.published AND t.tag<>'' GROUP BY t.tag ORDER BY count DESC,t.tag LIMIT 200) c",
    )
    .fetch_all(pool)
    .await?)
}
pub async fn post(pool: &PgPool, slug: &str) -> Result<Value> {
    sqlx::query_scalar("SELECT to_jsonb(c) FROM (SELECT p.slug,p.title,p.content,p.attachments,p.excerpt,p.tags,p.author_id,
        p.created_at,u.name AS author_name,p.cover_image FROM posts p LEFT JOIN users u ON p.author_id=u.id
        WHERE p.published AND p.slug=$1) c").bind(slug).fetch_optional(pool).await?.ok_or_else(missing)
}
pub const SEARCH_SQL: &str = include_str!("../sql/search.sql");
pub async fn search(pool: &PgPool, params: &Value) -> Result<Value> {
    search_on(pool, params, SEARCH_SQL).await
}
pub(crate) async fn search_on<'a>(
    pool: impl sqlx::Executor<'a, Database = sqlx::Postgres>,
    params: &Value,
    sql: &str,
) -> Result<Value> {
    let mut query = run("search.parse", params)?;
    let p = run("search.plan", &query)?;
    let (results, counts) = if field(&query, "q").is_empty() {
        (json!([]), json!({}))
    } else {
        let r = sqlx::query(sql)
            .bind(field(&query, "q"))
            .bind(field(&p, "term"))
            .bind(field(&p, "prefix"))
            .bind(field(&query, "sort"))
            .bind(field(&query, "type"))
            .bind(query["pageSize"].as_i64())
            .bind(p["offset"].as_i64())
            .fetch_one(pool)
            .await?;
        let mut counts = json!({});
        for key in ["post", "skill", "gallery", "all"] {
            counts[key] = r.try_get::<i32, _>(key)?.into()
        }
        (r.try_get("results")?, counts)
    };
    let summary = run("search.result", &json!({"query":query,"counts":counts}))?;
    for k in ["total", "totalPages", "counts"] {
        query[k] = summary[k].clone()
    }
    query["results"] = results;
    Ok(query)
}

pub async fn skills(pool: &PgPool, o: &Value) -> Result<Value> {
    let sort = match field(o, "sort") {
        "stars" => "stars",
        "created_at" => "created_at",
        _ => "updated_at",
    };
    let order = if o["order"] == "asc" { "ASC" } else { "DESC" };
    let size = o["pageSize"].as_i64().unwrap_or(12);
    let offset = (o["page"].as_i64().unwrap_or(1) - 1) * size;
    // Column and order come from the allowlist, values from bind parameters.
    let sql=format!("WITH matches AS MATERIALIZED (
        SELECT id,name,slug,description,chinese_summary,source_url,source_type,stars,tags,category,cover_image,created_at,updated_at FROM skills
        WHERE ($1::text IS NULL OR $1='all' OR category=$1)
          AND ($2::text IS NULL OR $2='all' OR source_type=$2)
          AND ($3::text IS NULL OR name ILIKE $3 OR description ILIKE $3 OR $3=ANY(tags)))
        SELECT jsonb_build_object('total',(SELECT count(*) FROM matches),'skills',COALESCE(
          (SELECT jsonb_agg(s) FROM (SELECT * FROM matches ORDER BY {sort} {order},id LIMIT $4 OFFSET $5) s),'[]'))");
    Ok(sqlx::query_scalar(&sql)
        .bind(o["category"].as_str())
        .bind(o["source_type"].as_str())
        .bind(o["search"].as_str().map(|s| format!("%{s}%")))
        .bind(size)
        .bind(offset)
        .fetch_one(pool)
        .await?)
}

pub async fn list(pool: &PgPool, op: &str) -> Result<Value> {
    let sql = match op {
        "getSkillCategories" => {
            "SELECT to_jsonb(c) FROM (SELECT category,COUNT(*)::int AS count FROM skills GROUP BY category ORDER BY count DESC) c"
        }
        "getEnabledHeroSlides" => {
            "SELECT to_jsonb(s) FROM hero_slides s WHERE enabled ORDER BY sort_order ASC NULLS LAST,created_at ASC"
        }
        "getEnabledProjects" => {
            "SELECT to_jsonb(p) FROM projects p WHERE enabled ORDER BY sort_order ASC,created_at DESC"
        }
        "getAllGalleryImages" => {
            "SELECT to_jsonb(g) FROM gallery_images g ORDER BY is_featured DESC,sort_order ASC,created_at DESC"
        }
        _ => return Err(missing()),
    };
    Ok(Value::Array(sqlx::query_scalar(sql).fetch_all(pool).await?))
}

pub async fn comments(pool: &PgPool, slug: &str) -> Result<Value> {
    let sql="SELECT to_jsonb(item) FROM (
         SELECT c.*,u.role AS user_role,u.avatar AS user_avatar,af.css_key AS equipped_frame_css_key,
                (SELECT COUNT(*)::int FROM comment_likes cl WHERE cl.comment_id=c.id) AS likes,
                FALSE AS user_liked
         FROM comments c LEFT JOIN users u ON u.id=c.user_id
         LEFT JOIN avatar_frames af ON af.id=u.equipped_frame AND af.enabled
         WHERE c.status='approved' AND c.post_slug=$1
           AND EXISTS (SELECT 1 FROM posts WHERE slug=$1 AND published)
         ORDER BY c.created_at ASC) item";
    Ok(Value::Array(
        sqlx::query_scalar(sql).bind(slug).fetch_all(pool).await?,
    ))
}

pub async fn rankings(pool: &PgPool, period: &str, limit: i64) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar("SELECT to_jsonb(g) FROM github_trending g
        WHERE period=$1 AND crawled_date=(SELECT max(crawled_date) FROM github_trending WHERE period=$1)
        ORDER BY CASE WHEN period='growth' THEN stars_gained END DESC,
        CASE WHEN period='growth' THEN stars END DESC,rank ASC LIMIT $2")
        .bind(period).bind(limit).fetch_all(pool).await?)
}
pub async fn languages(pool: &PgPool, period: &str) -> Result<Value> {
    Ok(Value::Array(sqlx::query_scalar("SELECT jsonb_build_object('language',language,'count',count(*)) FROM github_trending
        WHERE period=$1 AND language IS NOT NULL AND crawled_date=(SELECT max(crawled_date) FROM github_trending WHERE period=$1)
        GROUP BY language ORDER BY count(*) DESC,language").bind(period).fetch_all(pool).await?))
}
