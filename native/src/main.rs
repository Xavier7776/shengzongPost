mod account;
mod admin;
mod community;
mod data;
mod exams;
mod layout;
mod library;
mod likes;
mod ops;
mod pages;
mod routes;
mod seo;
mod session;
mod shop;
mod study;
mod workspace;

use axum::{
    Json, Router,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
    routing::get,
};
use serde_json::{Value, json};
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::{env, path::Path, time::Duration};
use tower_http::{
    compression::CompressionLayer,
    services::{ServeDir, ServeFile},
};

type Result<T> = std::result::Result<T, Failure>;
struct Failure(StatusCode, &'static str);
impl From<sqlx::Error> for Failure {
    fn from(e: sqlx::Error) -> Self {
        eprintln!(
            "database request failed: {:?}",
            e.as_database_error().and_then(|e| e.code())
        );
        Self(
            StatusCode::SERVICE_UNAVAILABLE,
            "数据暂时不可用，请稍后再试",
        )
    }
}
impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error":self.1}))).into_response()
    }
}
fn run(op: &str, input: &Value) -> Result<Value> {
    mindstack::dispatch(op, input).map_err(|e| Failure(StatusCode::BAD_REQUEST, e))
}
fn missing() -> Failure {
    Failure(StatusCode::NOT_FOUND, "未找到内容")
}
fn field<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}
fn rows(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

static ASSET_VERSION: std::sync::OnceLock<String> = std::sync::OnceLock::new();

fn asset_path(name: &str) -> String {
    format!(
        "/static/{}/{}",
        ASSET_VERSION.get().map(String::as_str).unwrap_or("test"),
        name
    )
}

// Bind the loader and the Wasm module to the same content version. This also
// versions wasm-bindgen's relative URL when a browser revisits after a deploy.
fn asset_version(root: &Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    for name in [
        "site.js",
        "research.js",
        "research_bg.wasm",
        "research.css",
        "site_bg.wasm",
        "site.css",
        "polish.css",
        "fonts.css",
        "work.css",
        "print.css",
        "skill.css",
        "desk.css",
    ] {
        let data = std::fs::read(root.join("dist").join(name))?;
        hash.update(data.len().to_be_bytes());
        hash.update(data);
    }
    Ok(format!("{:x}", hash.finalize())[..24].to_owned())
}

fn app(pool: PgPool, root: &Path) -> Router {
    let assets = root.join("assets");
    let public = root.join("../public");
    let files = Router::new()
        .nest_service(
            "/question-ocr",
            ServeDir::new(root.join("dist/question-ocr")),
        )
        .nest_service("/responsive", ServeDir::new(assets.join("responsive")))
        .nest_service("/fonts", ServeDir::new(assets.join("fonts")))
        .nest_service(
            asset_path("").trim_end_matches('/'),
            ServeDir::new(root.join("dist")),
        )
        .layer(axum::middleware::map_response(
            |mut response: Response| async move {
                if response.status().is_success() {
                    response.headers_mut().insert(
                        header::CACHE_CONTROL,
                        HeaderValue::from_static("public, max-age=31536000, immutable"),
                    );
                }
                response
            },
        ));
    let mut app = Router::new()
        .merge(files)
        .route("/healthz", get(|| async { Json(json!({"status":"ok"})) }))
        .route("/", get(pages::home))
        .route("/blog", get(pages::blog))
        .route(
            "/labs/drone.html",
            get(|| async {
                axum::response::Html(
                    include_str!("drone.html").replace("{{wasm}}", &asset_path("site.js")),
                )
            }),
        )
        .route("/blog/{slug}", get(pages::article))
        .route("/work", get(pages::work))
        .route("/work/{slug}", get(pages::project))
        .route("/work/{slug}/pdf", get(pages::print))
        .route("/gallery", get(pages::gallery))
        .route("/api/gallery/{id}/like", axum::routing::post(likes::like))
        .route("/skills", get(pages::skills))
        .route("/skills/{slug}", get(pages::skill))
        .route("/api/trending", get(routes::trending))
        .route("/search", get(pages::search))
        .route(
            "/api/auth/register",
            axum::routing::post(session::identity::register),
        )
        .route("/api/auth/verify", get(session::identity::verify))
        .route(
            "/api/user/forgot-password",
            axum::routing::post(session::identity::password).patch(session::identity::password),
        )
        .route(
            "/api/user/password",
            axum::routing::post(session::identity::password).patch(session::identity::password),
        )
        .route("/account-menu", get(session::pages::menu))
        .route("/login", get(session::pages::login))
        .route("/register", get(session::pages::register))
        .route("/verify", get(session::pages::verify))
        .route("/admin/login", get(session::github::login))
        .route(
            "/api/auth/signin/github",
            axum::routing::post(session::github::start),
        )
        .route("/api/auth/callback/github", get(session::github::callback))
        .route("/api/auth/session", get(session::session))
        .route(
            "/api/auth/dev-bypass",
            axum::routing::post(session::forbidden),
        )
        .route(
            "/api/auth/{*nextauth}",
            get(session::compat).post(session::compat),
        )
        .route("/api/auth/signout", axum::routing::post(session::logout))
        .route(
            "/api/auth/callback/credentials",
            axum::routing::post(session::credentials),
        )
        .route("/study", get(study::page))
        .merge(workspace::routes())
        .merge(library::routes())
        .route("/exams", get(exams::home))
        .route("/exams/template.csv", get(exams::template))
        .route("/exams/{slug}", get(exams::subject))
        .nest_service("/training", ServeDir::new(public.join("training")))
        .merge(account::routes())
        .merge(admin::routes())
        .merge(shop::routes())
        .nest_service(
            "/cursor-effects",
            ServeDir::new(public.join("cursor-effects")),
        )
        .route(
            "/admin/study-records",
            get(|| async { Redirect::temporary("/study") }),
        )
        .route(
            "/study/notes",
            get(|| async { Redirect::temporary("/notes?overview") }),
        )
        .route(
            "/admin/questions",
            get(|| async { Redirect::temporary("/study/questions") }),
        )
        .route("/api/search", get(routes::search))
        .route(
            "/api/public",
            get(|| async { Redirect::temporary("/api/posts/public") }),
        )
        .route("/api/posts/public", get(routes::posts))
        .merge(community::routes())
        .route("/api/skills", get(routes::skills))
        .route("/api/skills/{slug}", get(routes::skill))
        .route("/api/gallery", get(routes::gallery))
        .route("/api/og", get(seo::card))
        .route("/blog/{slug}/opengraph-image", get(seo::article))
        .route("/work/{slug}/opengraph-image", get(seo::project))
        .route("/robots.txt", get(routes::robots))
        .route("/feed.xml", get(routes::feed))
        .route("/sitemap.xml", get(routes::sitemap));
    for name in [
        "exams-share.png",
        "builder-share.png",
        "essay-share.png",
        "logo.png",
        "exam-notes.svg",
        "favicon.ico",
        "favicon-32x32.png",
        "apple-icon.png",
        "manifest.json",
        "study-window.webp",
        "study-window-small.webp",
    ] {
        app = app.route_service(&format!("/{name}"), ServeFile::new(public.join(name)));
    }
    app.fallback(||async{missing()}).with_state(pool)
        .layer(CompressionLayer::new())
        .layer(axum::middleware::map_response(|mut r:Response|async move{
            let headers=r.headers_mut();
            headers.insert(header::X_CONTENT_TYPE_OPTIONS,HeaderValue::from_static("nosniff"));
            headers.insert(header::REFERRER_POLICY,HeaderValue::from_static("strict-origin-when-cross-origin"));
            headers.entry(header::CONTENT_SECURITY_POLICY).or_insert(HeaderValue::from_static("default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; frame-src https://www.youtube.com https://player.bilibili.com; img-src 'self' https: data:; style-src 'self' 'unsafe-inline'; form-action 'self'"));
            headers.entry(header::CACHE_CONTROL).or_insert(HeaderValue::from_static("no-store"));
            r
        }))
}

#[tokio::main]
async fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    if !args.is_empty() {
        return ops::cli(&args).await.map_err(Into::into);
    }
    let db = env::var("MINDSTACK_DATABASE_URL")
        .map_err(|_| "Set MINDSTACK_DATABASE_URL to the PostgreSQL connection string")?;
    let root = env::var_os("MINDSTACK_ROOT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| env!("CARGO_MANIFEST_DIR").into());
    for name in [
        "dist/site.js",
        "dist/site_bg.wasm",
        "assets/site.css",
        "assets/polish.css",
        "assets/fonts.css",
        "../public/logo.png",
    ] {
        if !root.join(name).is_file() {
            return Err(format!("missing {name}, run native/build.sh first").into());
        }
    }
    pages::index_covers(&root.join("assets/responsive"));
    ASSET_VERSION
        .set(asset_version(&root)?)
        .expect("one initialization");
    let pool = PgPoolOptions::new()
        .max_connections(8)
        .acquire_timeout(Duration::from_secs(7))
        .after_connect(|conn, _| {
            Box::pin(async move {
                sqlx::query("SET default_transaction_read_only = on")
                    .execute(&mut *conn)
                    .await?;
                sqlx::query("SET statement_timeout = '8s'")
                    .execute(&mut *conn)
                    .await?;
                Ok(())
            })
        })
        .connect(&db)
        .await?;
    let addr = env::var("MINDSTACK_BIND").unwrap_or_else(|_| "127.0.0.1:3898".into());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("MindStack http://{}", listener.local_addr()?);
    let preview = env::var("MINDSTACK_PREVIEW_READONLY").as_deref() == Ok("1");
    let auth = session::Auth::from_env(preview.then_some(&pool)).await?;
    if preview {
        // Test schema compatibility without fetching a user record.
        sqlx::query("SELECT n.tags,w.revision,r.sync_removed FROM study_live_notes n, research_workbooks w, study_records r WHERE false").execute(&pool).await?;
    }
    let mut service = app(pool, &root)
        .layer(axum::Extension(auth))
        .layer(axum::Extension(likes::Writer::from_env().await?));
    if preview {
        service = service.layer(axum::middleware::from_fn(preview_only));
    }
    // Only accept edge metadata in the dedicated Vercel entrypoint.
    // A directly exposed Axum listener must keep using its TCP peer.
    if env::var("MINDSTACK_EDGE").as_deref() == Ok("vercel")
        && env::var("VERCEL").as_deref() == Ok("1")
    {
        service = service.layer(axum::middleware::from_fn(edge_peer));
    }
    axum::serve(
        listener,
        service.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(async {
        #[cfg(unix)]
        if let Ok(mut term) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            tokio::select! {_ = term.recv()=>{}, _=tokio::signal::ctrl_c()=>{}}
            return;
        }
        let _ = tokio::signal::ctrl_c().await;
    })
    .await?;
    Ok(())
}

async fn preview_only(req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    if !matches!(
        *req.method(),
        axum::http::Method::GET | axum::http::Method::HEAD
    ) || matches!(
        req.uri().path(),
        "/api/auth/verify" | "/api/auth/callback/github"
    ) {
        return (StatusCode::FORBIDDEN, Json(json!({"error":"预览环境只读"}))).into_response();
    }
    next.run(req).await
}
async fn edge_peer(mut request: axum::extract::Request, next: axum::middleware::Next) -> Response {
    if let Some(ip) = edge_ip(request.headers()) {
        request
            .extensions_mut()
            .insert(axum::extract::ConnectInfo(std::net::SocketAddr::new(ip, 0)));
    }
    next.run(request).await
}
fn edge_ip(headers: &axum::http::HeaderMap) -> Option<std::net::IpAddr> {
    let mut values = headers.get_all("x-vercel-forwarded-for").iter();
    let address = values.next()?.to_str().ok()?.trim().parse().ok()?;
    values.next().is_none().then_some(address)
}
#[cfg(test)]
#[test]
fn edge_only_accepts_one_vercel_address() {
    let mut h = axum::http::HeaderMap::new();
    h.insert("x-forwarded-for", "203.0.113.8".parse().unwrap());
    assert_eq!(edge_ip(&h), None);
    h.insert("x-vercel-forwarded-for", "2001:db8::3".parse().unwrap());
    assert_eq!(edge_ip(&h), Some("2001:db8::3".parse().unwrap()));
    h.append("x-vercel-forwarded-for", "203.0.113.8".parse().unwrap());
    assert_eq!(edge_ip(&h), None);
}
#[cfg(test)]
mod tests;
