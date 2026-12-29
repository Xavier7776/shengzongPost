use super::*;
pub(crate) mod pets;
use axum::extract::{ConnectInfo, FromRequest, Multipart, Request};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use reqwest::{Client, redirect::Policy};
use sha2::{Digest, Sha256};
use std::{io::Cursor, net::SocketAddr, time::Duration};

const MAX: usize = 11 * 1024 * 1024;
fn invalid() -> Failure {
    Failure(StatusCode::BAD_REQUEST, "文件或上传信息无效")
}
fn failed() -> Failure {
    Failure(StatusCode::BAD_GATEWAY, "上传失败，请稍后重试")
}
fn unavailable() -> Failure {
    Failure(StatusCode::SERVICE_UNAVAILABLE, "尚未配置资源存储")
}
#[cfg(not(test))]
fn setting(key: &str, default: &str) -> String {
    env::var(key)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default.to_owned())
}
struct Storage {
    repo: String,
    branch: String,
    token: String,
}
fn safe_part(v: &str) -> bool {
    !v.is_empty()
        && v.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}
impl Storage {
    fn new(repo: String, branch: String, token: String) -> Result<Self> {
        let (user, name) = repo.split_once('/').ok_or_else(unavailable)?;
        if !user.starts_with(|c: char| c.is_ascii_alphanumeric())
            || !user.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
            || matches!(name, "" | "." | "..")
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
        {
            return Err(unavailable());
        }
        let tail = branch.strip_prefix("assets/").ok_or_else(unavailable)?;
        if !tail.starts_with(|c: char| c.is_ascii_alphanumeric())
            || !tail.split('/').all(safe_part)
            || token.is_empty()
        {
            return Err(unavailable());
        }
        Ok(Self {
            repo,
            branch,
            token,
        })
    }
    #[cfg(test)]
    fn load() -> Result<Self> {
        Self::new(
            "fixture/media".into(),
            "assets/test".into(),
            "fixture".into(),
        )
    }
    #[cfg(not(test))]
    fn load() -> Result<Self> {
        Self::new(
            setting("GITHUB_ASSET_REPOSITORY", "Xavier7776/shengzongPost"),
            setting("GITHUB_ASSET_BRANCH", "assets/daily-learn-covers-20261111"),
            setting("GITHUB_ASSET_TOKEN", &setting("GITHUB_TOKEN", "")),
        )
    }
    async fn put(&self, path: &str, bytes: &[u8]) -> Result<String> {
        #[cfg(test)]
        let endpoint = mock_endpoint(&self.repo, path, bytes).await?;
        #[cfg(not(test))]
        let endpoint = format!("https://api.github.com/repos/{}/contents/{path}", self.repo);
        let body = json!({"message":format!("Store blog asset {path} [skip ci]"),"branch":self.branch,"content":STANDARD.encode(bytes)});
        let response = Client::builder()
            .redirect(Policy::none())
            .timeout(Duration::from_secs(60))
            .user_agent("MindStack-Asset-Storage")
            .build()
            .map_err(|_| failed())?
            .put(endpoint)
            .header("accept", "application/vnd.github+json")
            .header("content-type", "application/json")
            .header("X-GitHub-Api-Version", "2026-03-10")
            .bearer_auth(&self.token)
            .body(body.to_string())
            .send()
            .await
            .map_err(|_| failed())?;
        if !response.status().is_success() {
            return Err(failed());
        }
        let v: Value = serde_json::from_slice(&response.bytes().await.map_err(|_| failed())?)
            .map_err(|_| failed())?;
        self.checked(path, &v)
    }
    fn checked(&self, path: &str, v: &Value) -> Result<String> {
        let valid = |s: &str| {
            s.len() == 40
                && s.bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        };
        let rev = field(&v["commit"], "sha");
        if !valid(rev) || !valid(field(&v["content"], "sha")) || v["content"]["path"] != path {
            return Err(failed());
        }
        Ok(format!(
            "https://raw.githubusercontent.com/{}/{rev}/{path}",
            self.repo
        ))
    }
}
fn managed<'a>(repo: &str, id: &'a str) -> Result<&'a str> {
    let path = id
        .strip_prefix(&format!("github:{repo}:"))
        .ok_or_else(invalid)?;
    let mut parts = path
        .strip_prefix("uploads/")
        .ok_or_else(invalid)?
        .rsplit('/');
    let name = parts.next().ok_or_else(invalid)?;
    if name.is_empty()
        || name == "."
        || name.contains("..")
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        || !parts.all(safe_part)
    {
        return Err(invalid());
    }
    Ok(path)
}
pub(super) fn project_id(url: &str) -> Option<String> {
    let storage = Storage::load().ok()?;
    let (rev, path) = url
        .strip_prefix(&format!(
            "https://raw.githubusercontent.com/{}/",
            storage.repo
        ))?
        .split_once('/')?;
    if rev.len() != 40
        || !rev.bytes().all(|b| b.is_ascii_hexdigit())
        || !path.starts_with("uploads/arc-portfolio/projects/")
    {
        return None;
    }
    let id = format!("github:{}:{path}", storage.repo);
    managed(&storage.repo, &id).ok()?;
    Some(id)
}
pub(super) async fn remove(id: &str) -> Result<()> {
    if !id.starts_with("github:") {
        return Ok(());
    }
    let storage = Storage::load()?;
    let path = managed(&storage.repo, id)?;
    #[cfg(not(test))]
    let endpoint = format!(
        "https://api.github.com/repos/{}/contents/{path}",
        storage.repo
    );
    #[cfg(test)]
    let endpoint = mock_removal(path).await;
    remove_asset(&storage, path, &endpoint).await
}
async fn remove_asset(storage: &Storage, path: &str, endpoint: &str) -> Result<()> {
    let fail = || Failure(StatusCode::BAD_GATEWAY, "无法清理托管资源，请稍后重试");
    let client = Client::builder()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(15))
        .user_agent("MindStack-Asset-Storage")
        .build()
        .map_err(|_| fail())?;
    let request = |method| {
        client
            .request(method, endpoint)
            .header("accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2026-03-10")
            .bearer_auth(&storage.token)
    };
    let r = request(reqwest::Method::GET)
        .query(&[("ref", &storage.branch)])
        .send()
        .await
        .map_err(|_| fail())?;
    if r.status() == StatusCode::NOT_FOUND {
        return Ok(());
    }
    if !r.status().is_success() {
        return Err(fail());
    }
    let meta: Value =
        serde_json::from_slice(&r.bytes().await.map_err(|_| fail())?).map_err(|_| fail())?;
    let sha = field(&meta, "sha");
    if meta["type"] != "file"
        || meta["path"] != path
        || sha.len() != 40
        || !sha.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(fail());
    }
    let payload = json!({"message":format!("Remove blog asset {path} [skip ci]"),"branch":storage.branch,"sha":sha});
    request(reqwest::Method::DELETE)
        .header("content-type", "application/json")
        .body(payload.to_string())
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|_| fail())
        .and_then(|r| {
            if r.status().is_success() {
                Ok(())
            } else {
                Err(fail())
            }
        })
}
#[cfg(test)]
async fn mock_removal(path: &str) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}/contents", listener.local_addr().unwrap());
    let name = path.to_owned();
    let app = Router::new().route(
        "/contents",
        get(move |uri: Uri, h: HeaderMap| async move {
            assert_eq!(h["authorization"], "Bearer fixture");
            assert_eq!(
                routes::params(uri.query().map(str::to_owned))["ref"],
                "assets/test"
            );
            Json(json!({"type":"file","path":name,"sha":"c".repeat(40)}))
        })
        .delete(|h: HeaderMap, Json(v): Json<Value>| async move {
            assert_eq!(h["authorization"], "Bearer fixture");
            assert_eq!(v["branch"], "assets/test");
            assert_eq!(v["sha"], "c".repeat(40));
            StatusCode::OK
        }),
    );
    tokio::spawn(async move {
        let _ = tokio::time::timeout(Duration::from_secs(5), axum::serve(listener, app)).await;
    });
    endpoint
}
#[tokio::test]
async fn delete_contract() {
    let url = format!(
        "https://raw.githubusercontent.com/fixture/media/{}/uploads/arc-portfolio/projects/example.png",
        "a".repeat(40)
    );
    let id = project_id(&url).unwrap();
    assert!(project_id(&url.replace("projects/", "gallery/")).is_none());
    assert!(remove(&id).await.is_ok());
    assert!(remove("legacy-id").await.is_ok());
    assert!(
        remove("github:another/repo:uploads/logo.png")
            .await
            .is_err()
    );
}
#[test]
fn managed_scope() {
    assert_eq!(
        managed("a/b", "github:a/b:uploads/x/y.png").ok(),
        Some("uploads/x/y.png")
    );
    for bad in [
        "github:z/b:uploads/a.png",
        "github:a/b:uploads/../a",
        "github:a/b:uploads/%2e",
        "github:a/b:README.md",
    ] {
        assert!(managed("a/b", bad).is_err())
    }
}
struct Media {
    bytes: Vec<u8>,
    ext: &'static str,
    w: u32,
    h: u32,
}
fn prepare(target: &str, bytes: Vec<u8>) -> Result<Media> {
    if bytes.is_empty() {
        return Err(invalid());
    }
    if target == "markdown" {
        if std::str::from_utf8(&bytes).is_err() || bytes.contains(&0) {
            return Err(invalid());
        }
        return Ok(Media {
            bytes,
            ext: "md",
            w: 0,
            h: 0,
        });
    }
    let fmt = image::guess_format(&bytes).map_err(|_| invalid())?;
    let ext = match fmt {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg => "jpg",
        ImageFormat::WebP => "webp",
        ImageFormat::Gif => "gif",
        _ => return Err(invalid()),
    };
    let mut decoder = ImageReader::with_format(Cursor::new(&bytes), fmt)
        .into_decoder()
        .map_err(|_| invalid())?;
    let (w, h) = decoder.dimensions();
    if w == 0 || h == 0 || w.saturating_mul(h) > 64_000_000 {
        return Err(invalid());
    }
    if target != "avatar" {
        drop(decoder);
        return Ok(Media { bytes, ext, w, h });
    }
    if decoder.total_bytes() > 256 * 1024 * 1024 {
        return Err(invalid());
    }
    let orientation = decoder.orientation().map_err(|_| invalid())?;
    let mut img = DynamicImage::from_decoder(decoder).map_err(|_| invalid())?;
    img.apply_orientation(orientation);
    // Crop before scaling so a narrow panorama cannot allocate an enormous intermediate image.
    let side = img.width().min(img.height());
    let square = img.crop_imm(
        (img.width() - side) / 2,
        (img.height() - side) / 2,
        side,
        side,
    );
    let img = square.resize_exact(200, 200, image::imageops::FilterType::Lanczos3);
    let mut output = Cursor::new(Vec::new());
    img.write_to(&mut output, fmt).map_err(|_| invalid())?;
    Ok(Media {
        bytes: output.into_inner(),
        ext,
        w: 200,
        h: 200,
    })
}
fn key(plan: &Value, m: &Media, nonce: &str) -> Result<String> {
    let options = &plan["options"];
    let folder = field(options, "folder");
    let requested = field(options, "public_id")
        .rsplit('/')
        .next()
        .unwrap_or_default();
    let name = requested.strip_suffix(".md").unwrap_or(requested);
    if !folder.split('/').all(safe_part)
        || (!name.is_empty() && !safe_part(name))
        || !safe_part(nonce)
    {
        return Err(invalid());
    }
    let prefix = if name.is_empty() {
        String::new()
    } else {
        format!("{name}-")
    };
    let digest = format!("{:x}", Sha256::digest(&m.bytes));
    Ok(format!(
        "uploads/{folder}/{prefix}{nonce}-{}.{}",
        &digest[..12],
        m.ext
    ))
}
struct Form {
    fields: Value,
    bytes: Vec<u8>,
}
async fn parse(req: Request) -> Result<Form> {
    let mut data = Multipart::from_request(req, &())
        .await
        .map_err(|_| invalid())?;
    let mut fields = json!({});
    let mut bytes = None;
    while let Some(f) = data
        .next_field()
        .await
        .map_err(|e| Failure(e.status(), "上传内容过大或格式无效"))?
    {
        let k = f.name().unwrap_or_default().to_owned();
        if k == "file" {
            if bytes.is_some() {
                return Err(invalid());
            }
            let name = f
                .file_name()
                .filter(|s| {
                    !s.is_empty() && s.len() <= 512 && !s.contains(['\r', '\n', '\0', '/', '\\'])
                })
                .ok_or_else(invalid)?;
            fields["name"] = name.into();
            fields["mime"] = f.content_type().unwrap_or_default().into();
            let file = f
                .bytes()
                .await
                .map_err(|e| Failure(e.status(), "上传文件过大或格式无效"))?;
            fields["size"] = file.len().into();
            fields["signature"] = json!(&file[..12.min(file.len())]);
            bytes = Some(file.to_vec());
        } else if matches!(
            k.as_str(),
            "key" | "postSlug" | "tags" | "description" | "category" | "title"
        ) {
            let v = f.text().await.map_err(|_| invalid())?;
            if v.len() > 8192 || v.contains('\0') || fields.get(&k).is_some() {
                return Err(invalid());
            }
            fields[k] = v.into()
        }
    }
    Ok(Form {
        fields,
        bytes: bytes.ok_or_else(invalid)?,
    })
}
pub(super) async fn upload(
    Extension(auth): Extension<Auth>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    req: Request,
) -> Result<Response> {
    let target = match req.uri().path() {
        "/api/user/avatar" => "avatar",
        "/api/user/upload" => "submission",
        "/api/gallery/upload" => "gallery",
        "/api/projects/upload" => "project",
        "/api/slides/upload" => "slide",
        "/api/admin/shop/cursors/upload" => "cursor",
        "/api/posts/image" => "post",
        "/api/upload-md" => "markdown",
        _ => return Err(missing()),
    };
    let policy = run("asset.policy", &json!({"target":target}))?;
    let c = auth.config()?;
    let h = req.headers();
    c.guard(h)?;
    let a = c.actor(h).await?;
    if policy["role"] == "admin" && !a.admin
        || h.get("x-account-id")
            .is_some_and(|v| v != a.id.to_string().as_str())
    {
        return Err(session::denied());
    }
    if h.get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok()?.parse::<usize>().ok())
        .is_some_and(|n| n > MAX)
    {
        return Err(Failure(StatusCode::PAYLOAD_TOO_LARGE, "文件过大"));
    }
    if policy["role"] == "account" {
        likes::attempts(
            &c.db,
            &c.throttle,
            "upload",
            &a.id.to_string(),
            &peer.ip().to_string(),
            30,
            60,
            3600,
        )
        .await?
    }
    static ACTIVE: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
    let _permit = ACTIVE
        .try_acquire()
        .map_err(|_| Failure(StatusCode::TOO_MANY_REQUESTS, "请稍后重试"))?;
    let Form { mut fields, bytes } = parse(req).await?;
    let nonce = sqlx::query_scalar::<_, String>("SELECT gen_random_uuid()::text")
        .fetch_one(&c.db)
        .await?;
    fields["target"] = target.into();
    fields["actor"] = a.id.into();
    fields["nonce"] = nonce.clone().into();
    let plan = run("asset.upload", &fields)?;
    if plan["error"].is_string() {
        return Ok((StatusCode::BAD_REQUEST, Json(plan)).into_response());
    }
    let media = tokio::task::spawn_blocking(move || prepare(target, bytes))
        .await
        .map_err(|_| invalid())??;
    let path = key(&plan, &media, &nonce)?;
    let (url, repo) = {
        let storage = Storage::load()?;
        let url = storage.put(&path, &media.bytes).await?;
        (url, storage.repo)
    };
    let public_id = format!("github:{repo}:{path}");
    let db = &c.db;
    let result = match target {
        "avatar" => {
            sqlx::query("UPDATE users SET avatar=$2 WHERE id=$1")
                .bind(a.id)
                .bind(&url)
                .execute(db)
                .await?;
            json!({"url":url})
        }
        "gallery" => {
            let tags = rows(&plan["tags"])
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>();
            let saved=sqlx::query_scalar::<_,Value>("INSERT INTO gallery_images(url,public_id,title,category,description,tags,width,height) VALUES($1,$2,$3,$4,$5,$6,$7,$8) RETURNING to_jsonb(gallery_images)")
 .bind(&url).bind(&public_id).bind(field(&fields,"title")).bind(field(&fields,"category")).bind(field(&fields,"description")).bind(tags).bind(media.w as i32).bind(media.h as i32).fetch_one(db).await?;
            json!({"success":true,"image":saved})
        }
        "post" => {
            let id=sqlx::query_scalar::<_,Value>("INSERT INTO post_images(post_slug,url,public_id,filename,size,mime_type,uploaded_by) VALUES($1,$2,$3,$4,$5,$6,$7) RETURNING to_jsonb(id)")
 .bind(fields["postSlug"].as_str().filter(|s|!s.is_empty())).bind(&url).bind(&public_id).bind(field(&fields,"name")).bind(media.bytes.len() as i32).bind(field(&fields,"mime")).bind(a.id).fetch_one(db).await?;
            json!({"url":url,"id":id,"public_id":public_id})
        }
        "markdown" => json!({"url":url,"filename":fields["name"],"size":fields["size"]}),
        "cursor" => json!({"success":true,"url":url,"filename":plan["filename"]}),
        "project" => json!({"ok":true,"url":url,"public_id":public_id}),
        _ => json!({"ok":true,"url":url}),
    };
    Ok(Json(result).into_response())
}

#[cfg(test)]
async fn mock_endpoint(repo: &str, path: &str, bytes: &[u8]) -> Result<String> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!(
        "http://{}/repos/{repo}/contents/{path}",
        listener.local_addr().unwrap()
    );
    let route = format!("/repos/{repo}/contents/{path}");
    let expected = STANDARD.encode(bytes);
    let name = path.to_string();
    let (send, recv) = tokio::sync::oneshot::channel::<()>();
    let signal = std::sync::Arc::new(tokio::sync::Mutex::new(Some(send)));
    let app=Router::new().route(&route,axum::routing::put(move|h:HeaderMap,Json(body):Json<Value>|async move{
 assert_eq!(h["authorization"],"Bearer fixture");
 assert_eq!(body["branch"],"assets/test");
 assert_eq!(body["content"],expected);
 signal.lock().await.take().unwrap().send(()).unwrap();
 Json(json!({"commit":{"sha":"a".repeat(40)},"content":{"sha":"b".repeat(40),"path":name}}))
 }));
    tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                let _ = tokio::time::timeout(Duration::from_secs(10), recv).await;
            })
            .await
            .unwrap();
    });
    Ok(endpoint)
}
#[test]
fn asset_storage_limits() {
    for (r, b) in [
        ("a/b", "main"),
        ("a/b", "assets/../main"),
        ("a/b", "assets//foo"),
        ("a/..", "assets/images"),
        ("a/redirect?", "assets/images"),
    ] {
        assert!(Storage::new(r.into(), b.into(), "fixture".into()).is_err());
    }
    let store = Storage::load().ok().unwrap();
    assert!(store.checked("uploads/logo.png",&json!({"commit":{"sha":"a".repeat(40)},"content":{"sha":"b".repeat(40),"path":"other"}})).is_err());
    assert!(prepare("avatar", b"GIF89a".to_vec()).is_err());
    assert!(prepare("markdown", vec![0, 1, 2]).is_err());
    let mut png = Cursor::new(Vec::new());
    DynamicImage::new_rgb8(256, 100)
        .write_to(&mut png, ImageFormat::Png)
        .unwrap();
    let m = prepare("avatar", png.into_inner()).ok().unwrap();
    let img = image::load_from_memory(&m.bytes).unwrap();
    assert_eq!((img.width(), img.height()), (200, 200));
}

pub(crate) fn control(kind: &str, label: &str) -> maud::Markup {
    let accept = match kind {
        "markdown" => ".md,text/markdown",
        "cursor" => "image/gif",
        "avatar" => "image/jpeg,image/png,image/webp",
        _ => "image/jpeg,image/png,image/webp,image/gif",
    };
    maud::html! {
    div class="my-2 flex flex-wrap items-center gap-2" data-media=""{
    label class="inline-flex items-center gap-2 cursor-pointer text-sm text-blue-600 font-semibold hover:underline"{
    (layout::icon("image-plus","w-4 h-4"))(label)
    input type="file" class="sr-only" accept=(accept) data-asset=(kind) aria-label=(label);
    }
    small role="status" class="text-sm text-gray-500"{}
    }}
}
