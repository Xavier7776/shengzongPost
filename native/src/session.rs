//! Encrypted session cookies compatible with the existing NextAuth v4 site.
//! Only the database determines the actor. No API key or development bypass.
pub mod github;
pub mod identity;
pub mod pages;
use crate::*;
use axum::{Extension, extract::ConnectInfo, http::HeaderMap};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use chrono::Utc;
use ring::{
    aead, hkdf,
    rand::{SecureRandom, SystemRandom},
};
use sqlx::Row;
use std::{net::SocketAddr, sync::Arc};

#[derive(Clone, Default)]
pub struct Auth(pub Option<Arc<Config>>);
pub struct Config {
    pub db: PgPool,
    pub origin: String,
    secret: String,
    pub(crate) throttle: String,
}
pub struct Actor {
    pub id: i32,
    pub admin: bool,
    user: Value,
    exp: i64,
}

pub fn unavailable() -> Failure {
    Failure(StatusCode::SERVICE_UNAVAILABLE, "未配置账户服务")
}
pub fn denied() -> Failure {
    Failure(StatusCode::UNAUTHORIZED, "请重新登录。")
}
pub fn random<const N: usize>() -> Result<[u8; N]> {
    let mut out = [0; N];
    SystemRandom::new()
        .fill(&mut out)
        .map_err(|_| unavailable())?;
    Ok(out)
}
impl Auth {
    pub async fn from_env(
        preview: Option<&PgPool>,
    ) -> std::result::Result<Self, Box<dyn std::error::Error>> {
        let db = env::var("MINDSTACK_ACCOUNT_DATABASE_URL").ok();
        if preview.is_none() && db.is_none() {
            return Ok(Self(None));
        };
        let origin = env::var("MINDSTACK_ORIGIN")?;
        let url = url::Url::parse(&origin)?;
        if url.origin().ascii_serialization() != origin
            || !(url.scheme() == "https"
                || url.scheme() == "http"
                    && matches!(url.host_str(), Some("localhost" | "127.0.0.1")))
        {
            return Err("Invalid account origin".into());
        }
        let secret = env::var("NEXTAUTH_SECRET")?;
        let throttle = env::var("AUTH_RATE_LIMIT_SECRET").unwrap_or_else(|_| secret.clone());
        if secret.trim().len() < 32 || throttle.trim().is_empty() {
            return Err("Invalid account secrets".into());
        }
        let db = if let Some(pool) = preview {
            pool.clone()
        } else {
            PgPoolOptions::new()
                .max_connections(5)
                .acquire_timeout(Duration::from_secs(5))
                .connect(&db.ok_or("Missing account database")?)
                .await?
        };
        Ok(Self(Some(Arc::new(Config {
            db,
            origin,
            secret,
            throttle,
        }))))
    }
    pub fn config(&self) -> Result<&Config> {
        self.0.as_deref().ok_or_else(unavailable)
    }
}
pub fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut values = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|s| s.split(';'))
        .filter_map(|s| s.trim().split_once('='))
        .filter(|(k, _)| *k == name);
    let (_, v) = values.next()?;
    values.next().is_none().then_some(v)
}
impl Config {
    pub fn secure(&self) -> bool {
        self.origin.starts_with("https://")
    }
    fn name(&self) -> &'static str {
        if self.secure() {
            "__Secure-next-auth.session-token"
        } else {
            "next-auth.session-token"
        }
    }
    pub fn guard(&self, h: &HeaderMap) -> Result<()> {
        if h.get(header::ORIGIN).and_then(|v| v.to_str().ok()) != Some(self.origin.as_str())
            || h.get("sec-fetch-site")
                .is_some_and(|v| v != "same-origin" && v != "none")
        {
            return Err(Failure(StatusCode::FORBIDDEN, "跨站写入请求被拒绝"));
        }
        Ok(())
    }
    fn key(&self) -> aead::LessSafeKey {
        let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, &[]).extract(self.secret.as_bytes());
        let okm = prk
            .expand(
                &[b"NextAuth.js Generated Encryption Key"],
                &aead::AES_256_GCM,
            )
            .expect("32 bytes");
        aead::LessSafeKey::new(okm.into())
    }
    pub fn encode(&self, claims: &Value) -> Result<String> {
        let head = B64.encode(br#"{"alg":"dir","enc":"A256GCM"}"#);
        let iv = random::<12>()?;
        let mut body = claims.to_string().into_bytes();
        let tag = self
            .key()
            .seal_in_place_separate_tag(
                aead::Nonce::assume_unique_for_key(iv),
                aead::Aad::from(head.as_bytes()),
                &mut body,
            )
            .map_err(|_| unavailable())?;
        Ok(format!(
            "{head}..{}.{}.{}",
            B64.encode(iv),
            B64.encode(body),
            B64.encode(tag.as_ref())
        ))
    }
    pub fn decode(&self, s: &str) -> Option<Value> {
        let [head, "", iv, body, tag] =
            <[&str; 5]>::try_from(s.split('.').collect::<Vec<_>>()).ok()?
        else {
            return None;
        };
        let header: Value = serde_json::from_slice(&B64.decode(head).ok()?).ok()?;
        if header != json!({"alg":"dir","enc":"A256GCM"}) {
            return None;
        }
        let mut data = B64.decode(body).ok()?;
        let tag = B64.decode(tag).ok()?;
        if tag.len() != 16 {
            return None;
        }
        data.extend(tag);
        let clear = self
            .key()
            .open_in_place(
                aead::Nonce::try_assume_unique_for_key(&B64.decode(iv).ok()?).ok()?,
                aead::Aad::from(head.as_bytes()),
                &mut data,
            )
            .ok()?;
        let claims: Value = serde_json::from_slice(clear).ok()?;
        let now = Utc::now().timestamp();
        if claims["exp"].as_i64()? <= now
            || claims
                .get("nbf")
                .is_some_and(|n| n.as_i64().is_none_or(|x| x > now))
        {
            return None;
        }
        Some(claims)
    }
    fn stamp(&self, id: i32, hash: &str) -> String {
        use hmac::{Hmac, Mac};
        let mut mac = Hmac::<sha2::Sha256>::new_from_slice(self.secret.as_bytes()).expect("key");
        mac.update(format!("password-session\0{id}\0{hash}").as_bytes());
        format!("{:x}", mac.finalize().into_bytes())
    }
    pub async fn actor(&self, h: &HeaderMap) -> Result<Actor> {
        let claims = cookie(h, self.name())
            .and_then(|c| self.decode(c))
            .ok_or_else(denied)?;
        let id = field(&claims, "dbId")
            .parse::<i32>()
            .ok()
            .filter(|id| *id > 0)
            .ok_or_else(denied)?;
        let row = sqlx::query("SELECT email,name,password,role,avatar FROM users WHERE id=$1")
            .bind(id)
            .fetch_optional(&self.db)
            .await?
            .ok_or_else(denied)?;
        let email: String = row.try_get("email")?;
        let role: String = row.try_get("role")?;
        let valid = run(
            "identity.session",
            &json!({"operation":"refresh","github":false,
            "emailMatches":email.trim().to_lowercase()==field(&claims,"email").trim().to_lowercase(),
            "versionMatches":claims.get("passwordStamp").is_none_or(|v|v==&self.stamp(id,row.get("password")))}),
        )?;
        if valid != true {
            return Err(denied());
        }
        let admin = role == "admin" && claims["role"] == "admin";
        let image = row.get::<Option<String>, _>("avatar");
        Ok(Actor {
            id,
            admin,
            exp: claims["exp"].as_i64().unwrap(),
            user: json!({"id":id.to_string(),"email":email,"role":if admin{"admin"}else{"user"},"name":row.get::<String,_>("name"),"image":image.as_deref().map(layout::media)}),
        })
    }
    pub fn set_cookie(&self, r: &mut Response, name: &str, value: &str, ttl: i64) -> Result<()> {
        let secure = if self.secure() { "; Secure" } else { "" };
        let cookie =
            format!("{name}={value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={ttl}{secure}");
        r.headers_mut().append(
            header::SET_COOKIE,
            HeaderValue::from_str(&cookie).map_err(|_| unavailable())?,
        );
        Ok(())
    }
    pub fn issue(&self, row: &sqlx::postgres::PgRow, mut response: Response) -> Result<Response> {
        let id: i32 = row.try_get("id")?;
        let now = Utc::now().timestamp();
        let ttl = 30 * 86400;
        let token=self.encode(&json!({"dbId":id.to_string(),"sub":id.to_string(),"name":row.get::<String,_>("name"),
            "email":row.get::<String,_>("email"),"role":row.get::<String,_>("role"),"iat":now,"exp":now+ttl,
            "jti":B64.encode(random::<16>()?),"passwordStamp":self.stamp(id,row.get("password"))}))?;
        self.set_cookie(&mut response, self.name(), &token, ttl)?;
        Ok(response)
    }
}
pub async fn session(Extension(auth): Extension<Auth>, h: HeaderMap) -> Result<Json<Value>> {
    let actor = match auth.config()?.actor(&h).await {
        Ok(actor) => actor,
        Err(Failure(StatusCode::UNAUTHORIZED, _)) => return Ok(Json(json!({}))),
        Err(e) => return Err(e),
    };
    Ok(Json(
        json!({"user":actor.user,"expires":chrono::DateTime::from_timestamp(actor.exp,0).map(|d|d.to_rfc3339())}),
    ))
}
pub async fn logout(Extension(auth): Extension<Auth>, h: HeaderMap) -> Result<Response> {
    let c = auth.config()?;
    c.guard(&h)?;
    let mut r = Json(json!({"url":"/"})).into_response();
    c.set_cookie(&mut r, c.name(), "", 0)?;
    Ok(r)
}
pub async fn credentials(
    Extension(auth): Extension<Auth>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    body: axum::body::Body,
) -> Result<Response> {
    let c = auth.config()?;
    c.guard(&h)?;
    let data = crate::workspace::body(body, 8192).await?;
    let email = field(&data, "email").trim().to_lowercase();
    let pw = field(&data, "password").to_owned();
    if email.len() > 254 || !email.contains('@') || pw.is_empty() {
        return Err(denied());
    }
    crate::likes::attempts(
        &c.db,
        &c.throttle,
        "login",
        &email,
        &peer.ip().to_string(),
        12,
        40,
        900,
    )
    .await?;
    let row = sqlx::query("SELECT id,email,name,role,password,verified FROM users WHERE email=$1")
        .bind(email)
        .fetch_optional(&c.db)
        .await?
        .ok_or_else(denied)?;
    let hash: String = row.try_get("password")?;
    let valid = tokio::task::spawn_blocking(move || bcrypt::verify(pw, &hash).unwrap_or(false))
        .await
        .map_err(|_| unavailable())?;
    if run(
        "identity.session",
        &json!({"operation":"credentials","verified":row.get::<bool,_>("verified"),"passwordMatches":valid}),
    )? != true
    {
        return Err(denied());
    }
    c.issue(&row, Json(json!({"url":"/"})).into_response())
}
#[cfg(test)]
mod tests;
pub async fn forbidden() -> Result<Json<Value>> {
    Err(Failure(StatusCode::FORBIDDEN, "Forbidden"))
}
pub async fn compat(
    Extension(auth): Extension<Auth>,
    axum::extract::Path(action): axum::extract::Path<String>,
    method: axum::http::Method,
    h: HeaderMap,
) -> Result<Response> {
    use sha2::{Digest, Sha256};
    let c = auth.config()?;
    if method == axum::http::Method::POST {
        c.guard(&h)?;
        return Err(missing());
    }
    match action.as_str() {
        "signin" | "error" | "verify-request" => {
            Ok(axum::response::Redirect::temporary("/login").into_response())
        }
        "providers" => {
            let mut providers = json!({});
            for (id, name, kind) in [
                ("credentials", "Credentials", "credentials"),
                ("github", "GitHub", "oauth"),
            ] {
                if id == "github"
                    && ["GITHUB_ID", "GITHUB_SECRET"]
                        .iter()
                        .any(|key| std::env::var(key).unwrap_or_default().is_empty())
                {
                    continue;
                }
                providers[id] = json!({"id":id,"name":name,"type":kind,"signinUrl":format!("{}/api/auth/signin/{id}",c.origin),"callbackUrl":format!("{}/api/auth/callback/{id}",c.origin)})
            }
            Ok(Json(providers).into_response())
        }
        "csrf" => {
            let token: String = random::<32>()?.iter().map(|b| format!("{b:02x}")).collect();
            let hash = Sha256::new()
                .chain_update(&token)
                .chain_update(&c.secret)
                .finalize();
            let mut r = Json(json!({"csrfToken":token})).into_response();
            c.set_cookie(
                &mut r,
                if c.secure() {
                    "__Host-next-auth.csrf-token"
                } else {
                    "next-auth.csrf-token"
                },
                &format!("{token}%7C{hash:x}"),
                3600,
            )?;
            Ok(r)
        }
        _ => Err(missing()),
    }
}
