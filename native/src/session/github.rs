use super::*;
use axum::extract::Query;
use maud::html;
use std::collections::HashMap;
type Fields = HashMap<String, String>;
fn setting(key: &str) -> Result<String> {
    env::var(key)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(unavailable)
}
pub async fn login(Query(q): Query<Fields>) -> Result<Response> {
    let from = q.get("from").map(String::as_str).unwrap_or_default();
    let entry = run("admin.entry", &json!(from))?;
    let content = layout::view("ui.login", entry.clone(), |slot| {
        if slot == "signIn" {
            html! {form method="post" action=(format!("/api/auth/signin/github?from={}",layout::segment(from))){
                button class="w-full flex items-center justify-center gap-3 bg-gray-900 hover:bg-blue-600 text-white font-bold py-3.5 rounded-2xl transition-all duration-300 active:scale-95"{
                    (layout::icon("github","w-5 h-5")) "GitHub 登录"
                }
            }}
        } else {
            layout::empty()
        }
    })?;
    let mut page = layout::page("/admin/login", field(&entry, "title"), content)?.into_response();
    page.headers_mut().insert(header::CONTENT_SECURITY_POLICY,HeaderValue::from_static("default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; img-src 'self' https: data:; style-src 'self' 'unsafe-inline'; form-action 'self' https://github.com"));
    Ok(page)
}
const FLOW: &str = "mindstack.github";
fn callback_url(c: &Config) -> String {
    format!("{}/api/auth/callback/github", c.origin)
}
pub async fn start(
    Extension(auth): Extension<Auth>,
    Query(q): Query<Fields>,
    h: HeaderMap,
) -> Result<Response> {
    let c = auth.config()?;
    c.guard(&h)?;
    let state = B64.encode(random::<32>()?);
    let verifier = B64.encode(random::<32>()?);
    let challenge = B64.encode(ring::digest::digest(
        &ring::digest::SHA256,
        verifier.as_bytes(),
    ));
    let entry = run("admin.entry", &json!(q.get("from")))?;
    let flow=c.encode(&json!({"state":state,"verifier":verifier,"return":entry["callbackUrl"],"exp":Utc::now().timestamp()+600}))?;
    let mut url = url::Url::parse("https://github.com/login/oauth/authorize").unwrap();
    url.query_pairs_mut().extend_pairs([
        ("client_id", setting("GITHUB_ID")?),
        ("redirect_uri", callback_url(c)),
        ("state", state),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256".into()),
        ("scope", "read:user user:email".into()),
    ]);
    let mut reply = Redirect::to(url.as_str()).into_response();
    // A cross-origin OAuth redirect follows this same-origin POST.
    reply.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'none'; form-action 'self' https://github.com; frame-ancestors 'none'",
        ),
    );
    c.set_cookie(&mut reply, FLOW, &flow, 600)?;
    Ok(reply)
}
async fn fetch(req: reqwest::RequestBuilder) -> Result<Value> {
    let data = req
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|_| denied())?
        .bytes()
        .await
        .map_err(|_| denied())?;
    serde_json::from_slice(&data).map_err(|_| denied())
}
pub async fn callback(
    Extension(auth): Extension<Auth>,
    Query(q): Query<Fields>,
    h: HeaderMap,
) -> Result<Response> {
    let c = auth.config()?;
    let flow = cookie(&h, FLOW)
        .and_then(|s| c.decode(s))
        .ok_or_else(denied)?;
    if q.get("state").ok_or_else(denied)? != field(&flow, "state")
        || field(&flow, "verifier").is_empty()
    {
        return Err(denied());
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("MindStack")
        .build()
        .map_err(|_| unavailable())?;
    let token = fetch(
        client
            .post("https://github.com/login/oauth/access_token")
            .header("Accept", "application/json")
            .form(&[
                ("client_id", setting("GITHUB_ID")?),
                ("client_secret", setting("GITHUB_SECRET")?),
                ("code", q.get("code").ok_or_else(denied)?.clone()),
                ("redirect_uri", callback_url(c)),
                ("code_verifier", field(&flow, "verifier").to_owned()),
            ]),
    )
    .await?;
    let key = token["access_token"].as_str().ok_or_else(denied)?;
    let profile = fetch(client.get("https://api.github.com/user").bearer_auth(key)).await?;
    if run(
        "identity.session",
        &json!({"operation":"provider","github":true,"configured":true,"loginMatches":profile["login"]==setting("ADMIN_GITHUB_USERNAME")?}),
    )? != true
    {
        return Err(denied());
    }
    let emails = fetch(
        client
            .get("https://api.github.com/user/emails")
            .bearer_auth(key),
    )
    .await?;
    let primary = rows(&emails)
        .iter()
        .find(|e| e["primary"] == true && e["verified"] == true)
        .ok_or_else(denied)?;
    let email = field(primary, "email").trim().to_lowercase();
    if email.is_empty() {
        return Err(denied());
    }
    let account = sqlx::query(
        "SELECT id,email,name,password,role FROM users WHERE email=$1 AND role='admin'",
    )
    .bind(email)
    .fetch_optional(&c.db)
    .await?
    .ok_or_else(denied)?;
    let mut reply = c.issue(
        &account,
        Redirect::to(field(&flow, "return")).into_response(),
    )?;
    c.set_cookie(&mut reply, FLOW, "", 0)?;
    Ok(reply)
}
