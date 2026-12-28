//! Read only the site's historical Markdown attachments. Do not follow
//! redirects or accept arbitrary URLs embedded in project records.
use super::*;
use reqwest::{Client, Url, redirect::Policy};

pub(super) fn allowed(input: &str) -> Option<Url> {
    let url = Url::parse(input).ok()?;
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    let path = url.path();
    let ok = match url.host_str()? {
        "raw.githubusercontent.com" if url.query().is_none() => {
            let repo = env::var("GITHUB_ASSET_REPOSITORY")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "Xavier7776/shengzongPost".into());
            let tail = path.strip_prefix(&format!("/{}/", repo.trim()))?;
            let mut components = tail.split('/');
            let commit = components.next()?;
            let dir = components.next()?;
            let name = components.next_back()?;
            let simple = |s: &str| {
                !s.is_empty()
                    && s.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
            };
            commit.len() == 40
                && commit
                    .bytes()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
                && matches!(dir, "uploads" | "covers")
                && components.all(simple)
                && !name.is_empty()
                && !name.contains("..")
                && name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        }
        "res.cloudinary.com" => {
            let clouds = env::var("LEGACY_CLOUDINARY_CLOUD_NAMES")
                .or_else(|_| env::var("CLOUDINARY_CLOUD_NAME"))
                .unwrap_or_else(|_| "dazxe954m".into());
            let mut parts = path.strip_prefix('/')?.splitn(4, '/');
            let cloud = parts.next()?;
            !cloud.is_empty()
                && clouds.split(',').any(|s| cloud == s.trim())
                && matches!(parts.next()?, "image" | "raw" | "video")
                && parts.next()? == "upload"
                && (1..=1800).contains(&parts.next()?.len())
        }
        _ => false,
    };
    ok.then_some(url)
}
pub fn markdown(p: &Value) -> Option<&Value> {
    rows(&p["attachments"]).iter().find(|file| {
        file["size"].as_u64().unwrap_or_default() > 0
            && field(file, "filename")
                .to_ascii_lowercase()
                .ends_with(".md")
    })
}
pub async fn read(p: &Value) -> Option<String> {
    const LIMIT: usize = 10 * 1024 * 1024;
    let target = allowed(field(markdown(p)?, "url"))?;
    let client = Client::builder()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(20))
        .build()
        .ok()?;
    let mut response = client.get(target).send().await.ok()?;
    if !response.status().is_success()
        || response.content_length().is_some_and(|n| n > LIMIT as u64)
    {
        return None;
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if chunk.len() > LIMIT - body.len() {
            return None;
        }
        body.extend_from_slice(&chunk);
    }
    let text = String::from_utf8_lossy(&body).into_owned();
    (!text.trim().is_empty()).then_some(text)
}
#[test]
fn only_known_asset_hosts() {
    for url in [
        "http://res.cloudinary.com/foo/raw/upload/a.md",
        "https://example.org/a.md",
        "https://raw.githubusercontent.com/Xavier7776/shengzongPost/main/uploads/a.md",
        "https://res.cloudinary.com:8080/foo/raw/upload/a.md",
    ] {
        assert!(allowed(url).is_none());
    }
}

pub async fn download(RawQuery(q): RawQuery) -> Result<Response> {
    const LIMIT: usize = 64 * 1024 * 1024;
    let p = routes::params(q);
    let raw = field(&p, "url");
    let target = allowed(raw);
    let plan = run(
        "site.download",
        &json!({"missing":raw.is_empty(),"trusted":target.is_some(),"filename":p["filename"]}),
    )?;
    if plan.get("error").is_some() {
        return Ok((
            if raw.is_empty() {
                StatusCode::BAD_REQUEST
            } else {
                StatusCode::FORBIDDEN
            },
            Json(json!({"error":plan["error"]})),
        )
            .into_response());
    }
    let failed = || Failure(StatusCode::BAD_GATEWAY, "附件获取失败或重定向被拒绝");
    let large = || Failure(StatusCode::PAYLOAD_TOO_LARGE, "文件不能超过 64MB");
    static ACTIVE: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(3);
    let _permit = ACTIVE
        .try_acquire()
        .map_err(|_| Failure(StatusCode::TOO_MANY_REQUESTS, "请稍后重试"))?;
    let mut upstream = Client::builder()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|_| failed())?
        .get(target.ok_or_else(failed)?)
        .header("Accept", "application/octet-stream,*/*;q=0.8")
        .send()
        .await
        .map_err(|_| failed())?;
    if !upstream.status().is_success() {
        return Err(failed());
    }
    if upstream.content_length().is_some_and(|n| n > LIMIT as u64) {
        return Err(large());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = upstream.chunk().await.map_err(|_| failed())? {
        if chunk.len() > LIMIT - bytes.len() {
            return Err(large());
        }
        bytes.extend_from_slice(&chunk)
    }
    let name = format!(
        "attachment; filename*=UTF-8''{}",
        segment(field(&plan, "filename"))
    );
    Ok((
        [
            (header::CONTENT_TYPE, field(&plan, "mime")),
            (header::CONTENT_DISPOSITION, &name),
            (header::CACHE_CONTROL, "private, max-age=3600"),
        ],
        bytes,
    )
        .into_response())
}
