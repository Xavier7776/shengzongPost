use super::*;
pub(crate) static DATABASE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use tower::ServiceExt;

fn router(pool: PgPool) -> Router {
    app(pool, Path::new(env!("CARGO_MANIFEST_DIR")))
}
async fn request(app: &Router, method: &str, path: &str, status: u16) -> String {
    let reply = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(path)
                .method(method)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reply.status(), status, "{path}");
    assert!(
        reply
            .headers()
            .contains_key(header::CONTENT_SECURITY_POLICY)
    );
    String::from_utf8(
        to_bytes(reply.into_body(), 4 * 1024 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap()
}
#[test]
fn paths_and_html() {
    assert_eq!(layout::segment("a b/?#"), "a%20b%2F%3F%23");
    for u in ["javascript:alert(1)", "//example.invalid", r"/\other"] {
        assert_eq!(layout::media(u), "");
    }
    let title = layout::heading("<script>alert(1)</script>", true).into_string();
    assert!(title.contains("&lt;script&gt;"));
    assert_eq!(routes::params(Some("q=x+y&q=z".into()))["q"], "x y");
}
#[tokio::test]
async fn invalid_input_does_not_need_database() {
    let site = router(
        PgPoolOptions::new()
            .connect_lazy("postgres://localhost:1/unused")
            .unwrap(),
    );
    request(&site, "GET", "/healthz", 200).await;
    for path in [
        "/api/posts/public?limit=-1",
        "/api/posts/public?limit=51",
        "/api/comments",
        "/api/comments?slug=",
        "/api/trending?period=invalid",
    ] {
        request(&site, "GET", path, 400).await;
    }
    for path in ["/api/projects?admin=1", "/api/slides?admin=1"] {
        request(&site, "GET", path, 401).await;
    }
    request(&site, "POST", "/api/comments", 401).await;
    request(&site, "GET", "/static/../Cargo.toml", 404).await;
    request(&site, "GET", "/api/search?q=", 200).await;
}

#[tokio::test]
#[ignore = "requires new PostgreSQL database with baseline and tests/fixture.sql"]
async fn public_routes_on_isolated_database() {
    let _guard = DATABASE.lock().await;
    let pool =
        PgPool::connect(&env::var("MINDSTACK_TEST_DATABASE_URL").expect("isolated fixture URL"))
            .await
            .unwrap();
    let site = router(pool);
    for (path, marker) in [
        ("/", "polish.css"),
        ("/", "ms-hero-media"),
        ("/", "data-hero-earth"),
        ("/", "ms-home-accordion"),
        ("/", "ms-systems-grid"),
        ("/", "ms-reads-list"),
        ("/", "ms-bento"),
        ("/", "data-home-spot"),
        ("/", "ms-portal-grid"),
        ("/exams", "考证练习室"),
        ("/exams/ruankao-gaoxiang", "信息系统项目管理师"),
        ("/exams/builder", "自定义题库生成器"),
        ("/exams/essay", "AI 论文诊断室"),
        ("/exams/training", "员工培训试题模板"),
        ("/blog", "Rust 迁移随笔"),
        ("/blog", "data-obsidian"),
        ("/blog", "ms-blog-hero"),
        ("/blog/ci-public", "公开正文"),
        ("/blog/ci-public", "data-obsidian"),
        ("/search?q=Rust", "Rust"),
        ("/api/posts/public", "ci-public"),
        ("/api/posts/public?limit=1", "ci-public"),
        ("/api/comments?slug=rust-1", "可见评论"),
        ("/api/comments?slug=ci-draft", "[]"),
        ("/api/skills?includeCategories=1", "skill-qa"),
        ("/api/skills/skill-qa", "Test Skill"),
        ("/work", "Rust / Axum / WebAssembly"),
        ("/work", "测试作品"),
        ("/work", "data-obsidian"),
        ("/work", "ms-work-hero"),
        ("/work", "data-work-filters"),
        ("/work/visible", "ms-work-detail"),
        ("/work/visible", "<strong>技术</strong>"),
        ("/work/visible/pdf", "PDF 预览"),
        ("/skills", "data-ascii-canvas"),
        ("/skills", "site/daily1"),
        ("/skills?view=skills", "Test Skill"),
        ("/skills/skill-qa", "Test Skill"),
        ("/api/trending?period=weekly", "site/weekly1"),
        ("/api/trending?period=growth", "site/growth1"),
        ("/gallery", "视觉存档"),
        ("/api/gallery", "风光"),
        ("/api/projects", "测试作品"),
        ("/api/slides", "[]"),
        ("/api/search?q=private", "\"total\":0"),
        ("/sitemap.xml", "ci-public"),
        ("/feed.xml", "ci-public"),
    ] {
        let body = request(&site, "GET", path, 200).await;
        assert!(body.contains(marker), "{path} missing {marker}");
        for secret in [
            "private-unpublished-title",
            "private-project",
            "private-text",
            "unapproved-comment",
            "secret-comment",
            "draft-tag",
            "ci-draft",
            "not-a-password",
            "throw Error(1)",
        ] {
            assert!(!body.contains(secret), "{path} contains {secret}");
        }
        if !path.starts_with("/api/") {
            assert!(!body.contains("/_next/"));
        }
    }
    for path in ["/blog/ci-draft", "/work/hidden", "/work/hidden/pdf"] {
        request(&site, "GET", path, 404).await;
    }
    request(&site, "GET", "/api/skills/missing", 404).await;
}

#[tokio::test]
async fn assets_are_cacheable_but_pages_are_not() {
    let site = router(
        PgPoolOptions::new()
            .connect_lazy("postgres://localhost:1/unused")
            .unwrap(),
    );
    let cache = |path: &str| {
        let req = Request::builder().uri(path).body(Body::empty()).unwrap();
        let service = site.clone();
        async move {
            let res = service.oneshot(req).await.unwrap();
            assert_eq!(res.status(), 200);
            res.headers()[header::CACHE_CONTROL]
                .to_str()
                .unwrap()
                .to_string()
        }
    };
    assert!(
        cache("/fonts/13971731025ec697-s.p.woff2")
            .await
            .contains("immutable")
    );
    assert_eq!(cache("/healthz").await, "no-store");
}
