use super::*;
use crate::workspace::{body, reply};
use axum::{body::Body, extract::RawQuery};
use hmac::{Hmac, Mac};
use maud::html;
use sha2::Sha256;

fn address(s: &str) -> Option<String> {
    let email = s.trim().to_lowercase();
    let (local, domain) = email.split_once('@')?;
    let (name, tld) = domain.rsplit_once('.')?;
    (!local.is_empty()
        && !name.is_empty()
        && !domain.contains('@')
        && tld.chars().count() >= 2
        && email.len() <= 254
        && !email
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || "<>;,\"".contains(c)))
    .then_some(email)
}
fn password_ok(pw: &str) -> bool {
    pw.len() <= 72 && pw.encode_utf16().count() >= 12
}
async fn hash(pw: &str) -> Result<String> {
    let owned = pw.to_owned();
    tokio::task::spawn_blocking(move || bcrypt::hash(owned, 12))
        .await
        .map_err(|_| unavailable())?
        .map_err(|_| unavailable())
}
pub(super) fn token_hash(c: &Config, token: &str) -> String {
    let scope = if token.len() == 6 {
        "password-reset"
    } else {
        "email-verification"
    };
    let mut mac = Hmac::<Sha256>::new_from_slice(c.secret.as_bytes()).expect("HMAC key");
    mac.update(format!("{scope}\0{token}").as_bytes());
    format!("h1:{:x}", mac.finalize().into_bytes())
}
fn send_error() -> Failure {
    Failure(StatusCode::SERVICE_UNAVAILABLE, "邮件发送失败，请稍后再试")
}
fn mail_key() -> Result<String> {
    env::var("RESEND_API_KEY")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(send_error)
}
async fn send(key: &str, to: &str, subject: &str, markup: maud::Markup) -> Result<()> {
    deliver(key, to, subject, markup, None).await
}
async fn deliver(
    key: &str,
    to: &str,
    subject: &str,
    markup: maud::Markup,
    reply_to: Option<&str>,
) -> Result<()> {
    let from =
        env::var("EMAIL_FROM").unwrap_or_else(|_| "MindStack <noreply@zshengzong.top>".to_owned());
    let mut data = json!({"from":from,"to":[to],"subject":subject,"html":markup.into_string()});
    if let Some(email) = reply_to {
        data["reply_to"] = json!(email)
    }
    let response = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|_| send_error())?
        .post("https://api.resend.com/emails")
        .bearer_auth(key)
        .header("Content-Type", "application/json")
        .body(data.to_string())
        .send()
        .await
        .map_err(|_| send_error())?;
    if !response.status().is_success() {
        return Err(send_error());
    }
    Ok(())
}
async fn allowed(c: &Config, scope: &str, id: &str, peer: SocketAddr) -> Result<bool> {
    let (account, ip, seconds) = match scope {
        "registration" | "forgot-send" => (3, 8, 3600),
        "password-send" => (4, 12, 3600),
        "forgot-verify" | "password-verify" => (8, 30, 1800),
        _ => return Err(unavailable()),
    };
    match likes::attempts(
        &c.db,
        &c.throttle,
        scope,
        id,
        &peer.ip().to_string(),
        account,
        ip,
        seconds,
    )
    .await
    {
        Ok(()) => Ok(true),
        Err(Failure(StatusCode::TOO_MANY_REQUESTS, _)) => Ok(false),
        Err(e) => Err(e),
    }
}
pub async fn register(
    Extension(auth): Extension<Auth>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    raw: Body,
) -> Result<Response> {
    let c = auth.config()?;
    c.guard(&h)?;
    let input = body(raw, 8192).await?;
    let email = address(field(&input, "email"));
    let pw = field(&input, "password");
    let mut checks =
        json!({"name":input["name"],"emailValid":email.is_some(),"passwordValid":password_ok(pw)});
    let step = run("identity.register", &checks)?;
    if step["action"] != "check" {
        return reply(step);
    }
    let email = email.ok_or_else(denied)?;
    let allow = allowed(c, "registration", &email, peer).await?;
    checks["allowed"] = allow.into();
    if allow {
        checks["exists"] =
            sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM users WHERE email=$1)")
                .bind(&email)
                .fetch_one(&c.db)
                .await?
                .into();
    }
    let step = run("identity.register", &checks)?;
    if step["action"] != "create" {
        return reply(step);
    }
    let key = mail_key()?;
    let token = random::<32>()?
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let hash = hash(pw).await?;
    let name = field(&step, "name");
    let link = format!("{}/api/auth/verify?token={token}", c.origin);
    let mut tx = c.db.begin().await?;
    let inserted=sqlx::query("INSERT INTO users(email,name,password,verify_token,token_expires) VALUES($1,$2,$3,$4,now()+interval '24 hours') ON CONFLICT(email) DO NOTHING")
        .bind(&email).bind(name).bind(hash).bind(token_hash(c,&token)).execute(&mut *tx).await?;
    if inserted.rows_affected() == 0 {
        return Err(Failure(StatusCode::CONFLICT, "该邮箱已注册"));
    }
    send(&key,&email,"验证你的 ARC. 账号",html!{h1{"ARC."}p{(name)"，请点击下面的链接激活账号。"}a href=(link){"验证邮箱"}p{"链接 24 小时内有效。"}}).await?;
    tx.commit().await?;
    Ok(Json(json!({"ok":true})).into_response())
}
pub async fn verify(Extension(auth): Extension<Auth>, RawQuery(q): RawQuery) -> Result<Redirect> {
    let params = routes::params(q);
    let token = field(&params, "token");
    let mut state = json!({"valid":token.len()==64&&token.bytes().all(|b|b.is_ascii_hexdigit()&&!b.is_ascii_uppercase())});
    if run("identity.verify", &state)? == "lookup" {
        let c = auth.config()?;
        let row=sqlx::query_as::<_,(i32,bool)>("SELECT id,verified FROM users WHERE verify_token IN ($1,$2) AND token_expires>now() LIMIT 1")
            .bind(token_hash(c,token)).bind(token).fetch_optional(&c.db).await?;
        state["found"] = row.is_some().into();
        if let Some((id, verified)) = row {
            state["verified"] = verified.into();
            if run("identity.verify", &state)? == "confirm" {
                let n=sqlx::query("UPDATE users SET verified=true,verify_token=NULL,token_expires=NULL WHERE id=$1 AND verify_token IN ($2,$3) AND token_expires>now()")
                    .bind(id).bind(token_hash(c,token)).bind(token).execute(&c.db).await?.rows_affected();
                state["committed"] = (n == 1).into()
            }
        }
    }
    let status = run("identity.verify", &state)?;
    Ok(Redirect::temporary(&format!(
        "/verify?status={}",
        status.as_str().unwrap_or("error")
    )))
}
pub async fn password(
    Extension(auth): Extension<Auth>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    method: axum::http::Method,
    uri: axum::http::Uri,
    raw: Body,
) -> Result<Response> {
    let c = auth.config()?;
    c.guard(&h)?;
    let reset = uri.path() == "/api/user/forgot-password";
    let verify = method == axum::http::Method::PATCH;
    let actor = if reset {
        None
    } else {
        Some(c.actor(&h).await?.id)
    };
    let input = if reset || verify {
        body(raw, 8192).await?
    } else {
        axum::body::to_bytes(raw, 8192)
            .await
            .map_err(|_| Failure(StatusCode::PAYLOAD_TOO_LARGE, "请求体过大"))?;
        Value::Null
    };
    let email = address(field(&input, "email"));
    let pw = field(&input, "newPassword");
    let code = field(&input, "code");
    let mut state = json!({"mode":if reset{"reset"}else{"change"},"actor":actor,"verify":verify,"emailValid":email.is_some(),"passwordValid":password_ok(pw),"codeValid":code.len()==6&&code.bytes().all(|b|b.is_ascii_digit())});
    let decide = |s: &Value| run("identity.password", s);
    let step = decide(&state)?;
    if step["action"] != "quota" {
        return reply(step);
    }
    let key = actor
        .map(|id| id.to_string())
        .or_else(|| email.clone())
        .ok_or_else(denied)?;
    state["allowed"] = allowed(c, field(&step, "scope"), &key, peer).await?.into();
    if state["allowed"] == false {
        return reply(decide(&state)?);
    }
    let row = sqlx::query_as::<_, (i32, String, String)>(
        "SELECT id,email,password FROM users WHERE
        (CASE WHEN $1::int IS NULL THEN lower(email)=$2 ELSE id=$1 END)
        AND (NOT $3::boolean OR (verify_token IN ($4,$5) AND token_expires>now())) LIMIT 1",
    )
    .bind(actor)
    .bind(&email)
    .bind(verify)
    .bind(token_hash(c, code))
    .bind(code)
    .fetch_optional(&c.db)
    .await?;
    state["found"] = row.is_some().into();
    state["local"] = row.as_ref().is_some_and(|(_, _, p)| !p.is_empty()).into();
    let mut target = email.unwrap_or_default();
    if let Some((id, mail, old)) = row {
        target = mail;
        let step = decide(&state)?;
        if step["action"] == "update" {
            let next = hash(pw).await?;
            let n=sqlx::query("UPDATE users SET password=$1,verify_token=NULL,token_expires=NULL WHERE id=$2 AND password=$3 AND verify_token IN ($4,$5) AND token_expires>now()")
                .bind(next).bind(id).bind(old).bind(token_hash(c,code)).bind(code).execute(&c.db).await?.rows_affected();
            state["committed"] = (n == 1).into();
        } else if step["action"] == "send" {
            let mut sent = false;
            if let Ok(api_key) = mail_key() {
                let code = loop {
                    let n = u32::from_le_bytes(random::<4>()?);
                    if n < u32::MAX / 900000 * 900000 {
                        break (100000 + n % 900000).to_string();
                    }
                };
                let mut tx = c.db.begin().await?;
                sqlx::query("UPDATE users SET verify_token=$1,token_expires=now()+interval '10 minutes' WHERE id=$2").bind(token_hash(c,&code)).bind(id).execute(&mut *tx).await?;
                let subject = if reset {
                    "【MindStack】重置密码验证码"
                } else {
                    "【MindStack】修改密码验证码"
                };
                sent=send(&api_key,&target,subject,html!{h2{(subject)}p{"验证码有效期为 10 分钟，请勿泄露给他人。"}strong style="font-size:28px;letter-spacing:0.15em"{(code)}p{"如果不是你本人操作，请忽略本邮件。"}}).await.is_ok();
                if sent {
                    tx.commit().await?
                }
            }
            state["sent"] = sent.into();
        }
    }
    let step = decide(&state)?;
    if step["action"] != "masked" {
        return reply(step);
    }
    let (local, domain) = target.split_once('@').unwrap_or_default();
    let masked = format!("{}***@{domain}", local.chars().take(2).collect::<String>());
    Ok(Json(json!({"ok":true,"email":masked})).into_response())
}

pub async fn contact(
    Extension(auth): Extension<Auth>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    raw: Body,
) -> Result<Json<Value>> {
    let c = auth.config()?;
    c.guard(&h)?;
    let mut b = body(raw, 65536).await?;
    let invalid = || Failure(StatusCode::BAD_REQUEST, "请填写所有必填字段");
    let email = address(field(&b, "email")).ok_or_else(invalid)?;
    b["email"] = json!(email);
    let d = run("site.contact", &b)?;
    let name = field(&d, "name");
    if d.is_null() || name.chars().any(char::is_control) {
        return Err(invalid());
    }
    likes::attempts(
        &c.db,
        &c.throttle,
        "contact",
        &email,
        &peer.ip().to_string(),
        3,
        8,
        3600,
    )
    .await?;
    deliver(&mail_key()?,"1808571411@qq.com",&format!("[ARC Portfolio] 新消息来自 {name}"),html!{
 h1{"收到一条新消息"}h2{(name)}p{(email)}pre style="white-space:pre-wrap"{(field(&d,"message"))}
 },Some(&email)).await?;
    Ok(Json(json!({"success":true})))
}
