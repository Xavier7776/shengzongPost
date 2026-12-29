use crate::{session::Auth, *};
use axum::{
    Extension,
    body::Body,
    extract::Path as Param,
    http::{HeaderMap, Method, Uri},
    routing::{patch, post},
};
mod catalog;
pub(crate) mod media;
mod moderate;
pub(crate) mod publication;
pub(crate) mod views;

pub fn routes() -> Router<PgPool> {
    Router::new()
        .route(
            "/api/admin/learn/{slug}",
            get(publication::read).patch(publication::revise),
        )
        .route("/api/internal/learn/publish", post(publication::publish))
        .route("/api/admin/shop/pets/browse", get(media::pets::browse))
        .route("/api/admin/shop/pets/import", post(media::pets::import))
        .route("/admin/shop", get(catalog::manage))
        .route("/admin/gallery", get(catalog::manage))
        .route("/admin/projects", get(catalog::manage))
        .route("/admin/slides", get(catalog::manage))
        .route("/admin/post-images", get(catalog::manage))
        .route("/admin/analytics", get(catalog::analytics))
        .route("/api/analytics/stats", get(catalog::analytics))
        .route(
            "/api/posts/image",
            get(catalog::read)
                .post(media::upload)
                .delete(catalog::write),
        )
        .route("/api/upload-md", post(media::upload))
        .route("/api/user/avatar", post(media::upload))
        .route("/api/user/upload", post(media::upload))
        .route("/api/gallery/upload", post(media::upload))
        .route("/api/projects/upload", post(media::upload))
        .route("/api/slides/upload", post(media::upload))
        .route("/api/admin/shop/cursors/upload", post(media::upload))
        .layer(axum::extract::DefaultBodyLimit::max(11 * 1024 * 1024))
        .route("/api/slides", get(catalog::read).post(catalog::write))
        .route(
            "/api/slides/{id}",
            patch(catalog::write).delete(catalog::write),
        )
        .route("/api/projects", get(catalog::read).post(catalog::write))
        .route(
            "/api/projects/{id}",
            patch(catalog::write).delete(catalog::write),
        )
        .route(
            "/api/gallery/{id}",
            patch(catalog::write).delete(catalog::write),
        )
        .route(
            "/api/admin/shop/frames",
            get(catalog::read).post(catalog::write),
        )
        .route(
            "/api/admin/shop/frames/{id}",
            patch(catalog::write).delete(catalog::write),
        )
        .route(
            "/api/admin/shop/cursors",
            get(catalog::read).post(catalog::write),
        )
        .route(
            "/api/admin/shop/cursors/{id}",
            patch(catalog::write).delete(catalog::write),
        )
        .route("/admin", get(views::dashboard))
        .route("/admin/new", get(views::editor))
        .route("/admin/edit/{slug}", get(views::editor))
        .route("/admin/comments", get(views::queue))
        .route("/admin/reviews", get(views::queue))
        .route("/api/posts", post(article))
        .route("/api/posts/batch", post(article))
        .route(
            "/api/posts/{slug}",
            get(read).patch(article).delete(article),
        )
        .route("/api/admin/users", get(list))
        .route("/api/comments/all", get(list))
        .route("/api/edit-requests/all", get(list))
        .route(
            "/api/comments/{id}",
            patch(moderate::decision).delete(moderate::decision),
        )
        .route(
            "/api/edit-requests/all/{id}",
            get(moderate::detail).patch(moderate::decision),
        )
        .route("/api/admin/preview", post(preview))
        .route("/api/edit-requests/preview", post(submission_preview))
}
fn bad() -> Failure {
    Failure(StatusCode::BAD_REQUEST, "请检查提交内容")
}
fn conflict() -> Failure {
    Failure(
        StatusCode::CONFLICT,
        "内容已变更、受精读版本保护或名称已被占用，请核对后重试。",
    )
}
fn db_error(e: sqlx::Error) -> Failure {
    if e.as_database_error()
        .is_some_and(|e| e.is_unique_violation() || e.is_foreign_key_violation())
    {
        conflict()
    } else {
        e.into()
    }
}
async fn gate<'a>(auth: &'a Auth, h: &HeaderMap, write: bool) -> Result<&'a session::Config> {
    let c = auth.config()?;
    if write {
        c.guard(h)?
    }
    library::admin(c, h).await?;
    Ok(c)
}
async fn page_db(auth: &Auth, h: &HeaderMap) -> Result<Option<PgPool>> {
    match gate(auth, h, false).await {
        Ok(c) => Ok(Some(c.db.clone())),
        Err(Failure(StatusCode::UNAUTHORIZED, _)) => Ok(None),
        Err(e) => Err(e),
    }
}
fn login() -> Response {
    Redirect::temporary("/admin/login").into_response()
}
async fn lists(db: &PgPool, kind: &str) -> Result<Vec<Value>> {
    let sql = match kind {
        "comments" => {
            "SELECT to_jsonb(a) FROM (SELECT c.*,u.role AS user_role,u.avatar AS user_avatar FROM comments c LEFT JOIN users u ON c.user_id=u.id ORDER BY c.created_at DESC) a"
        }
        "reviews" => {
            "SELECT to_jsonb(a) FROM (SELECT r.*,u.name AS user_name,u.avatar AS user_avatar,coalesce(p.title,r.title) AS post_title FROM post_edit_requests r JOIN users u ON u.id=r.user_id LEFT JOIN posts p ON p.slug=r.post_slug ORDER BY r.created_at DESC) a"
        }
        "users" => {
            "SELECT jsonb_build_object('id',id,'name',name,'avatar',avatar) FROM users ORDER BY role DESC,id"
        }
        _ => return Err(missing()),
    };
    Ok(sqlx::query_scalar(sql).fetch_all(db).await?)
}
async fn list(
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    uri: Uri,
) -> Result<Json<Vec<Value>>> {
    let c = gate(&auth, &h, false).await?;
    Ok(Json(
        lists(
            &c.db,
            match uri.path() {
                "/api/admin/users" => "users",
                "/api/comments/all" => "comments",
                _ => "reviews",
            },
        )
        .await?,
    ))
}
async fn get_post(db: &PgPool, slug: &str) -> Result<Value> {
    sqlx::query_scalar("SELECT to_jsonb(a) FROM (SELECT p.*,u.name AS author_name FROM posts p LEFT JOIN users u ON p.author_id=u.id WHERE p.slug=$1) a").bind(slug).fetch_optional(db).await?.ok_or_else(missing)
}
async fn read(
    Extension(auth): Extension<Auth>,
    axum::extract::State(public): axum::extract::State<PgPool>,
    h: HeaderMap,
    Param(slug): Param<String>,
) -> Result<Json<Value>> {
    if let Some(c) = auth.0
        && library::admin(&c, &h).await.is_ok()
    {
        return Ok(Json(get_post(&c.db, &slug).await?));
    }
    Ok(Json(data::post(&public, &slug).await?))
}
fn clean(s: &str) -> String {
    pages::content::clean(s)
}
async fn submission_preview(
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    raw: Body,
) -> Result<Json<Value>> {
    let c = auth.config()?;
    c.guard(&h)?;
    c.actor(&h).await?;
    let b = workspace::body(raw, 1024 * 1024).await?;
    Ok(Json(
        json!({"html":pages::content::render(field(&b,"content"),false).into_string()}),
    ))
}
async fn preview(Extension(auth): Extension<Auth>, h: HeaderMap, raw: Body) -> Result<Json<Value>> {
    gate(&auth, &h, true).await?;
    let b = workspace::body(raw, 4 * 1024 * 1024).await?;
    let s = field(&b, "content");
    let html = if s.trim_start().starts_with('<') {
        clean(s)
    } else {
        let mut out = String::new();
        pulldown_cmark::html::push_html(&mut out, pulldown_cmark::Parser::new(s));
        clean(&out)
    };
    Ok(Json(json!({"html":html})))
}
async fn article(
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    uri: Uri,
    method: Method,
    Param(params): Param<std::collections::HashMap<String, String>>,
    raw: Body,
) -> Result<Response> {
    let c = gate(&auth, &h, true).await?;
    let op = match (uri.path(), method) {
        ("/api/posts", _) => "article.create",
        ("/api/posts/batch", Method::POST) => "article.batch",
        (_, Method::DELETE) => "article.delete",
        _ => "article.patch",
    };
    let b = if op == "article.delete" {
        Value::Null
    } else {
        workspace::body(raw, 4 * 1024 * 1024).await?
    };
    let plan = run(
        "api.begin",
        &json!({"op":op,"admin":true,"params":params,"body":b}),
    )?;
    if plan.get("status").is_some() {
        return workspace::reply(plan);
    }
    let call = &plan["calls"][0];
    let args = &call[1];
    let result = match call[0].as_str().unwrap_or_default() {
        "publish" | "unpublish" | "delete" => {
            let slugs: Vec<_> = rows(&args[0]).iter().filter_map(Value::as_str).collect();
            let mut q=sqlx::query_scalar::<_,Value>(if call[0]=="delete"{"DELETE FROM posts WHERE slug=ANY($1) RETURNING jsonb_build_object('slug',slug)"}else{"UPDATE posts SET published=$2,updated_at=now() WHERE slug=ANY($1) RETURNING jsonb_build_object('slug',slug)"}).bind(slugs);
            if call[0] != "delete" {
                q = q.bind(call[0] == "publish")
            }
            Value::Array(q.fetch_all(&c.db).await.map_err(db_error)?)
        }
        "deletePost" => {
            sqlx::query("DELETE FROM posts WHERE slug=$1")
                .bind(args[0].as_str())
                .execute(&c.db)
                .await
                .map_err(db_error)?;
            Value::Null
        }
        "create" => save(&c.db, None, args[0].clone(), None).await?,
        "updatePost" => {
            save(
                &c.db,
                args[0].as_str(),
                args[1].clone(),
                b["expected"].as_str(),
            )
            .await?
        }
        _ => return Err(bad()),
    };
    workspace::reply(run(
        "api.finish",
        &json!({"op":op,"context":plan["context"],"values":[result]}),
    )?)
}
async fn save(
    db: &PgPool,
    slug: Option<&str>,
    mut d: Value,
    expected: Option<&str>,
) -> Result<Value> {
    for (k, max) in [("slug", 160), ("title", 300), ("content", 4_194_304)] {
        if let Some(v) = d.get(k)
            && v.as_str().is_none_or(|v| {
                v.trim().is_empty() || v.encode_utf16().count() > max || v.contains('\0')
            })
        {
            return Err(bad());
        }
    }
    if let Some(v) = d.get("content") {
        d["content"] = json!(clean(v.as_str().ok_or_else(bad)?));
    }
    if d.get("published").is_some_and(|v| !v.is_boolean())
        || d.get("attachments").is_some_and(|v| !v.is_array())
        || d.get("tags").is_some_and(|v| {
            v.as_array().is_none_or(|a| {
                a.len() > 30
                    || a.iter()
                        .any(|s| s.as_str().is_none_or(|s| s.encode_utf16().count() > 100))
            })
        })
    {
        return Err(bad());
    }
    let tags = d["tags"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>());
    let author = d["author_id"]
        .as_i64()
        .map(i32::try_from)
        .transpose()
        .map_err(|_| bad())?;
    let insert="INSERT INTO posts(slug,title,excerpt,content,tags,published,cover_image,attachments,author_id)
 VALUES($1,$2,coalesce($3,''),$4,$5,$6,$7,$8,coalesce($9,(SELECT id FROM users WHERE role='admin' ORDER BY id LIMIT 1))) RETURNING to_jsonb(posts)";
    let update="UPDATE posts SET slug=coalesce($1,slug),title=coalesce($2,title),excerpt=coalesce($3,excerpt),content=coalesce($4,content),tags=coalesce($5,tags),published=coalesce($6,published),cover_image=coalesce($7,cover_image),attachments=coalesce($8,attachments),author_id=coalesce($9,author_id),updated_at=now()
 WHERE slug=$10 AND ($11::text IS NULL OR updated_at=$11::text::timestamptz)
 AND NOT EXISTS(SELECT 1 FROM learn_editions l WHERE l.post_id=posts.id AND
 (coalesce($1,slug),coalesce($2,title),coalesce($3,excerpt),coalesce($4,content),coalesce($5,tags)) IS DISTINCT FROM (slug,title,excerpt,content,tags))
 RETURNING to_jsonb(posts)";
    let mut q = sqlx::query_scalar(if slug.is_some() { update } else { insert })
        .bind(d["slug"].as_str())
        .bind(d["title"].as_str())
        .bind(d["excerpt"].as_str())
        .bind(d["content"].as_str())
        .bind(tags)
        .bind(d["published"].as_bool())
        .bind(d["cover_image"].as_str())
        .bind(d.get("attachments"))
        .bind(author);
    if let Some(key) = slug {
        q = q.bind(key).bind(expected)
    }
    q.fetch_optional(db)
        .await
        .map_err(db_error)?
        .ok_or_else(conflict)
}
