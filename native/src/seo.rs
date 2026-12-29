use crate::*;
use ab_glyph::{Font, FontArc, ScaleFont, point};
use axum::extract::{Path as Param, RawQuery, State};
use image::{Rgb, RgbImage};
use maud::{Markup, PreEscaped, html};
use std::sync::LazyLock;
const TAG: &str = "以严谨的美学标准构建数字化体验";
pub fn head(path: &str, title: &str, v: &Value) -> Markup {
    if [
        "/admin",
        "/dashboard",
        "/study",
        "/notes",
        "/profile",
        "/login",
        "/register",
        "/verify",
        "/notifications",
    ]
    .iter()
    .any(|p| path == *p || path.starts_with(&format!("{p}/")))
    {
        return html! {};
    }
    let base = routes::base();
    let url = format!("{base}{path}");
    let post = path.starts_with("/blog/");
    let work = path.starts_with("/work/");
    let summary = ["excerpt", "chinese_summary", "description", "tagline"]
        .iter()
        .map(|k| field(v, k).trim())
        .find(|s| !s.is_empty())
        .unwrap_or(match path {
            "/gallery" => "摄影与视觉作品存档",
            "/exams" => "免费模拟题、答案解析和错题重练",
            "/exams/training" => "员工培训试题模板、学员卷和讲师解析",
            "/exams/builder" => "从表格生成可在线试做的单选练习",
            "/exams/essay" => "检查项目草稿的结构与论证",
            _ if path.starts_with("/exams/") => title,
            _ => TAG,
        })
        .chars()
        .take(180)
        .collect::<String>();
    let img = match path {
        "/gallery" => format!("{base}/api/og?kind=gallery"),
        "/exams/training" => format!("{base}/training/sample.png"),
        "/exams/builder" => format!("{base}/builder-share.png"),
        "/exams/essay" => format!("{base}/essay-share.png"),
        _ if path.starts_with("/exams") => format!("{base}/exams-share.png"),
        _ if post || work => format!("{url}/opengraph-image"),
        _ => format!("{base}/api/og?kind=home"),
    };
    let kind = if post {
        "BlogPosting"
    } else if work {
        "CreativeWork"
    } else if path.starts_with("/skills/") && !v.is_null() {
        "SoftwareApplication"
    } else if path == "/" {
        "WebSite"
    } else if path == "/exams" {
        "CollectionPage"
    } else if path.starts_with("/exams/") {
        "LearningResource"
    } else {
        "WebPage"
    };
    let mut info = json!({"@context":"https://schema.org","@type":kind,"name":title,"description":summary,"url":url,"image":img,"inLanguage":"zh-CN"});
    if post {
        info["headline"] = v["title"].clone();
        info["datePublished"] = v["created_at"].clone();
        info["author"] =
            json!({"@type":"Person","name":v["author_name"].as_str().unwrap_or("ARC")});
    }
    if path == "/exams" {
        info["hasPart"]=Value::Array(exams::CATALOG.iter().map(|s|json!({"@type":"LearningResource","name":s["name"],"url":format!("{base}/exams/{}",field(s,"id"))})).collect());
    }
    if path.starts_with("/exams/") {
        info = json!([info,{"@context":"https://schema.org","@type":"BreadcrumbList","itemListElement":[{"@type":"ListItem","position":1,"name":"考证练习室","item":format!("{base}/exams")},{"@type":"ListItem","position":2,"name":title,"item":url}]}]);
    }
    html! {
    link rel="canonical" href=(&url);
    meta name="description" content=(&summary);
    meta property="og:site_name" content="MindStack";
    meta property="og:type" content=(if post{"article"}else{"website"});
    meta property="og:url" content=(&url);
    meta property="og:title" content=(title);meta property="og:description" content=(&summary);
    meta property="og:image" content=(&img);meta property="og:image:width" content="1200";meta property="og:image:height" content="630";
    meta name="twitter:card" content="summary_large_image";meta name="twitter:title" content=(title);meta name="twitter:description" content=(summary);meta name="twitter:image" content=(img);
    script type="application/ld+json"{(PreEscaped(info.to_string().replace('<',"\\u003c").replace('>',"\\u003e").replace('&',"\\u0026")))}
    }
}
static FONT: LazyLock<Option<FontArc>> = LazyLock::new(|| {
    [
        env::var("MINDSTACK_OG_FONT").unwrap_or_default(),
        "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc".into(),
        "C:/Windows/Fonts/msyh.ttc".into(),
        "/System/Library/Fonts/PingFang.ttc".into(),
    ]
    .iter()
    .find_map(|path| FontArc::try_from_vec(std::fs::read(path).ok()?).ok())
});
fn draw(
    img: &mut RgbImage,
    font: &FontArc,
    text: &str,
    size: f32,
    y: f32,
    lines: usize,
    color: [u8; 3],
) {
    let font = font.as_scaled(size);
    let mut x = 80.;
    let mut line = 0;
    for ch in text.chars().take(300) {
        let id = font.glyph_id(ch);
        let width = font.h_advance(id);
        if x + width > 1120. || ch == '\n' {
            line += 1;
            if line >= lines {
                break;
            }
            x = 80.;
            if ch == '\n' {
                continue;
            }
        }
        let mut g = font.scaled_glyph(ch);
        g.position = point(x, y + line as f32 * size * 1.12);
        if let Some(out) = font.outline_glyph(g) {
            let b = out.px_bounds();
            out.draw(|dx, dy, a| {
                if let Some(p) = img.get_pixel_mut_checked(
                    (b.min.x as i32 + dx as i32) as u32,
                    (b.min.y as i32 + dy as i32) as u32,
                ) {
                    for (dst, src) in p.0.iter_mut().zip(color) {
                        *dst = (*dst as f32 * (1. - a) + src as f32 * a) as u8;
                    }
                }
            });
        }
        x += width;
    }
}
struct Card(String, String, String, String);
fn render(Card(label, title, summary, footer): Card) -> Option<Vec<u8>> {
    let font = FONT.as_ref()?;
    let mut img = RgbImage::from_fn(1200, 630, |x, y| {
        let a = (1. - (x as f32 - 240.).hypot(y as f32 - 100.) / 770.).max(0.);
        let b = (1. - (x as f32 - 960.).hypot(y as f32 - 520.) / 490.).max(0.);
        Rgb([
            (10. + 9. * a + 12. * b) as u8,
            (10. + 20. * a + 16. * b) as u8,
            (10. + 42. * a + 41. * b) as u8,
        ])
    });
    draw(&mut img, font, &label, 36., 94., 1, [128, 179, 255]);
    draw(
        &mut img,
        font,
        &title,
        if title.chars().count() > 32 { 53. } else { 75. },
        217.,
        3,
        [250, 250, 252],
    );
    draw(&mut img, font, &summary, 32., 462., 2, [179, 188, 207]);
    draw(&mut img, font, &footer, 27., 568., 1, [145, 158, 181]);
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).ok()?;
    Some(buf.into_inner())
}
async fn png(card: Card) -> Result<Response> {
    static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(3);
    let busy = || Failure(StatusCode::SERVICE_UNAVAILABLE, "分享图暂时不可用");
    let slot = SLOTS.try_acquire().map_err(|_| busy())?;
    let bytes = tokio::task::spawn_blocking(move || {
        let _permit = slot;
        render(card)
    })
    .await
    .map_err(|_| busy())?
    .ok_or_else(busy)?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/png"),
            (
                header::CACHE_CONTROL,
                "public, max-age=600, stale-while-revalidate=3600",
            ),
        ],
        bytes,
    )
        .into_response())
}
pub async fn card(State(db): State<PgPool>, RawQuery(raw): RawQuery) -> Result<Response> {
    if routes::params(raw)["kind"] == "gallery" {
        let n = sqlx::query_scalar::<_, i64>("SELECT count(*) FROM gallery_images")
            .fetch_one(&db)
            .await
            .unwrap_or_default();
        png(Card(
            "MindStack · Gallery".into(),
            "视觉存档".into(),
            if n > 0 {
                format!("{n} 件摄影与视觉作品")
            } else {
                "极简主义摄影与视觉创作".into()
            },
            routes::base(),
        ))
        .await
    } else {
        png(Card(
            "MindStack".into(),
            "以严谨的美学标准\n构建数字化体验".into(),
            "博客 · 作品 · 视觉存档 · AI Skills".into(),
            routes::base(),
        ))
        .await
    }
}
pub async fn article(State(db): State<PgPool>, Param(slug): Param<String>) -> Result<Response> {
    let v=sqlx::query_scalar::<_,Value>("SELECT jsonb_build_object('title',title,'excerpt',excerpt,'author',coalesce((SELECT name FROM users WHERE id=author_id),'ARC'),'date',created_at::date) FROM posts WHERE published AND slug=$1").bind(slug).fetch_optional(&db).await?;
    let v = v.unwrap_or_else(|| json!({"title":"MindStack","excerpt":TAG}));
    png(Card(
        "MindStack · Blog".into(),
        field(&v, "title").into(),
        field(&v, "excerpt").into(),
        format!("{}    {}", field(&v, "author"), field(&v, "date")),
    ))
    .await
}
pub async fn project(State(db): State<PgPool>, Param(slug): Param<String>) -> Result<Response> {
    let v = sqlx::query_scalar::<_, Value>(
        "SELECT to_jsonb(p) FROM projects p WHERE enabled AND slug=$1",
    )
    .bind(slug)
    .fetch_optional(&db)
    .await?
    .unwrap_or_else(|| json!({"name":"MindStack"}));
    png(Card(
        "MindStack · Work".into(),
        field(&v, "name").into(),
        field(&v, "description").into(),
        format!(
            "{}    {}",
            field(&v, "year"),
            rows(&v["tech_stack"])
                .iter()
                .filter_map(Value::as_str)
                .take(6)
                .collect::<Vec<_>>()
                .join(" · ")
        ),
    ))
    .await
}
#[test]
fn share_markup_escapes_title() {
    let s = head(
        "/blog/example",
        "</script><img>",
        &json!({"title":"</script>"}),
    )
    .into_string();
    assert_eq!(s.matches("</script>").count(), 1);
    assert!(s.contains("opengraph-image") && s.contains("canonical"));
}
