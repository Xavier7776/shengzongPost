use super::*;
use chrono::Utc;
use hmac::{Hmac, Mac};
use sha2::Sha256;

pub(super) async fn research(
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    uri: Uri,
    method: Method,
    Param(params): Param<std::collections::HashMap<String, String>>,
    raw: Body,
) -> Result<Response> {
    let c = auth.config()?;
    if method != Method::GET {
        c.guard(&h)?
    }
    let uid = c.actor(&h).await?.id;
    if h.get("x-account-id")
        .is_some_and(|v| v != uid.to_string().as_str())
    {
        return Err(session::denied());
    }
    if uri.path() == "/api/research/ws-url" {
        let urls = [research::endpoint().map(|u| u.to_string())];
        return workspace::reply(run(
            "site.research",
            &json!({"authenticated":true,"urls":urls}),
        )?);
    }
    let op = match method {
        Method::POST => "research.create",
        Method::DELETE => "research.delete",
        _ if params.contains_key("id") => "research.detail",
        _ => "research.list",
    };
    let body = if method == Method::POST {
        workspace::body(raw, 4 * 1024 * 1024).await?
    } else {
        Value::Null
    };
    let plan = run(
        "api.begin",
        &json!({"op":op,"actor":uid,"body":body,"params":params}),
    )?;
    if plan.get("status").is_some() {
        return workspace::reply(plan);
    }
    let args = &plan["calls"][0][1];
    let db = &c.db;
    let v=match op{
 "research.list"=>Value::Array(sqlx::query_scalar("SELECT to_jsonb(a) FROM (SELECT id,topic,model,language,status,elapsed_seconds,created_at FROM research_reports WHERE user_id=$1 ORDER BY created_at DESC LIMIT 50) a").bind(uid).fetch_all(db).await?),
 "research.detail"=>sqlx::query_scalar("SELECT to_jsonb(r) FROM research_reports r WHERE user_id=$1 AND id=$2").bind(uid).bind(args[1].as_i64()).fetch_optional(db).await?.unwrap_or_default(),
 "research.delete"=>{sqlx::query("DELETE FROM research_reports WHERE user_id=$1 AND id=$2").bind(uid).bind(args[1].as_i64()).execute(db).await?;Value::Null}
 _=>{
 let d=&args[0];
 let seconds=d["elapsed_seconds"].as_f64().unwrap_or_default().round() as i32;
 sqlx::query_scalar("INSERT INTO research_reports(user_id,topic,model,language,status,report_content,elapsed_seconds) VALUES($1,$2,$3,$4,$5,$6,$7) RETURNING to_jsonb(research_reports)")
 .bind(uid).bind(field(d,"topic")).bind(field(d,"model")).bind(field(d,"language")).bind(field(d,"status")).bind(field(d,"report_content")).bind(seconds).fetch_one(db).await?
 }
 };
    workspace::reply(run("api.finish", &json!({"op":op,"values":[v]}))?)
}

pub(super) async fn csp(
    Extension(auth): Extension<Auth>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    raw: Body,
) -> Result<StatusCode> {
    let c = auth.config()?;
    c.guard(&h)?;
    let ip = peer.ip().to_string();
    if likes::attempts(&c.db, &c.throttle, "csp", &ip, &ip, 10, 10, 60)
        .await
        .is_ok()
        && let Ok(b) = workspace::body(raw, 65536).await
    {
        let reports = run("site.reports", &b)?;
        for r in rows(&reports) {
            eprintln!("[csp report-only] {}", r)
        }
    }
    Ok(StatusCode::NO_CONTENT)
}
pub(super) async fn visit(
    Extension(auth): Extension<Auth>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    raw: Body,
) -> Result<StatusCode> {
    let c = auth.config()?;
    c.guard(&h)?;
    let Ok(b) = workspace::body(raw, 4096).await else {
        return Ok(StatusCode::NO_CONTENT);
    };
    let path = field(&b, "path")
        .split(['?', '#'])
        .next()
        .unwrap_or_default();
    if !path.starts_with('/') || path.starts_with("//") || path.contains('\\') {
        return Ok(StatusCode::NO_CONTENT);
    }
    let Ok(target) = url::Url::parse(&format!("https://analytics.invalid{path}")) else {
        return Ok(StatusCode::NO_CONTENT);
    };
    let d = run(
        "site.visit",
        &json!({"path":target.path(),"visitorId":b["visitorId"],"sessionId":b["sessionId"]}),
    )?;
    if d.is_null() {
        return Ok(StatusCode::NO_CONTENT);
    }
    let ip = peer.ip().to_string();
    let visitor = field(&d, "visitorId");
    if likes::attempts(&c.db, &c.throttle, "analytics", visitor, &ip, 60, 120, 60)
        .await
        .is_err()
    {
        return Ok(StatusCode::NO_CONTENT);
    }
    let refer = url::Url::parse(field(&b, "referrer"))
        .ok()
        .filter(|u| {
            matches!(u.scheme(), "https" | "http")
                && u.username().is_empty()
                && u.password().is_none()
        })
        .map(|u| {
            u.origin()
                .ascii_serialization()
                .chars()
                .take(500)
                .collect::<String>()
        });
    let key = env::var("ANALYTICS_IP_SALT")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| env::var("NEXTAUTH_SECRET").ok());
    let hash = key.and_then(|key| {
        let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).ok()?;
        mac.update(format!("{}\0{ip}", Utc::now().date_naive()).as_bytes());
        Some(format!("{:x}", mac.finalize().into_bytes())[..32].to_string())
    });
    let logged = c.actor(&h).await.is_ok();
    sqlx::query("INSERT INTO visitor_tracking(visitor_id,session_id,path,referrer,ip_hash,is_logged_in) VALUES($1,$2,$3,$4,$5,$6)").bind(visitor).bind(field(&d,"sessionId")).bind(field(&d,"path")).bind(refer).bind(hash).bind(logged).execute(&c.db).await?;
    Ok(StatusCode::NO_CONTENT)
}
