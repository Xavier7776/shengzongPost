use super::*;
use crate::layout::{icon, media, segment};
use maud::html;
fn link(s: &str) -> bool {
    !s.contains(['\\', '\n', '\r'])
        && url::Url::parse(s).is_ok_and(|u| {
            matches!(u.scheme(), "https" | "http")
                && u.has_host()
                && u.username().is_empty()
                && u.password().is_none()
        })
}
async fn info(db: &PgPool, uid: i32, private: bool) -> Result<Value> {
    let sql = if private {
        "SELECT to_jsonb(a) FROM (SELECT u.id,u.name,u.email,u.phone,u.avatar,u.location,u.website,u.github_url,u.twitter_url,u.bio,u.title,u.motto,u.tech_stack,u.points,u.equipped_frame,f.css_key AS equipped_frame_css_key,to_jsonb(c) AS equipped_cursor_effect FROM users u LEFT JOIN avatar_frames f ON f.id=u.equipped_frame AND f.enabled LEFT JOIN cursor_effects c ON c.id=u.equipped_cursor_effect AND c.enabled WHERE u.id=$1) a"
    } else {
        "SELECT to_jsonb(a) FROM (SELECT u.id,u.name,u.avatar,u.location,u.website,u.github_url,u.twitter_url,u.bio,u.title,u.motto,u.tech_stack,u.created_at,f.css_key AS equipped_frame_css_key FROM users u LEFT JOIN avatar_frames f ON f.id=u.equipped_frame AND f.enabled WHERE u.id=$1) a"
    };
    let mut data: Value = sqlx::query_scalar(sql)
        .bind(uid)
        .fetch_optional(db)
        .await?
        .ok_or_else(missing)?;
    for k in ["website", "github_url", "twitter_url"] {
        if !link(field(&data, k)) {
            data[k] = Value::Null
        }
    }
    if media(field(&data, "avatar")).is_empty() {
        data["avatar"] = Value::Null
    }
    Ok(data)
}
pub(super) async fn get(
    State(db): State<PgPool>,
    auth: Option<Extension<Auth>>,
    h: HeaderMap,
    RawQuery(q): RawQuery,
) -> Result<Json<Value>> {
    if let Some(v) = routes::params(q).get("id") {
        let uid = v
            .as_str()
            .and_then(|s| s.parse::<i32>().ok())
            .filter(|&u| u > 0)
            .ok_or_else(bad)?;
        return Ok(Json(info(&db, uid, false).await?));
    }
    let Extension(auth) = auth.ok_or_else(session::denied)?;
    let c = auth.config()?;
    let a = c.actor(&h).await?;
    Ok(Json(info(&c.db, a.id, true).await?))
}
pub(super) async fn update(
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    raw: Body,
) -> Result<Response> {
    let c = auth.config()?;
    c.guard(&h)?;
    let uid = c.actor(&h).await?.id;
    if h.get("x-account-id")
        .is_some_and(|v| v != uid.to_string().as_str())
    {
        return Err(session::denied());
    }
    let b = workspace::body(raw, 65536).await?;
    let unsafe_link = ["website", "github_url", "twitter_url"].iter().any(|k| {
        let s = field(&b, k).trim();
        !s.is_empty() && !link(s)
    });
    let avatar = field(&b, "avatar");
    let d = run(
        "site.profile",
        &json!({"body":b,"unsafeLink":unsafe_link,"unsafeAvatar":!avatar.is_empty()&&media(avatar).is_empty()}),
    )?;
    if d.get("error").is_some() {
        return Ok((StatusCode::BAD_REQUEST, Json(d)).into_response());
    }
    sqlx::query("UPDATE users SET name=$2,phone=$3,bio=$4,avatar=$5,location=$6,website=$7,github_url=$8,twitter_url=$9,motto=$10,tech_stack=$11,title=$12 WHERE id=$1")
 .bind(uid).bind(d["name"].as_str()).bind(d["phone"].as_str()).bind(d["bio"].as_str()).bind(d["avatar"].as_str()).bind(d["location"].as_str()).bind(d["website"].as_str()).bind(d["github_url"].as_str()).bind(d["twitter_url"].as_str()).bind(d["motto"].as_str()).bind(rows(&d["tech_stack"]).iter().filter_map(Value::as_str).collect::<Vec<_>>()).bind(d["title"].as_str()).execute(&c.db).await?;
    Ok(Json(json!({"ok":true})).into_response())
}
const FORM: &str = "w-full bg-gray-50 rounded-xl px-4 py-3 text-sm outline-none border border-gray-100 focus:border-blue-500";
const BUTTON: &str = "px-5 py-3 bg-blue-600 hover:bg-blue-700 text-white text-sm font-bold rounded-xl transition-colors";
fn avatar(v: &Value) -> maud::Markup {
    let src = field(v, "avatar");
    shop::decorated(
        field(v, "equipped_frame_css_key"),
        html! {
        @if src.is_empty(){div class="w-24 h-24 rounded-full bg-blue-600 text-white flex items-center justify-center text-3xl font-black"{(field(v,"name").chars().next().unwrap_or('A'))}}
        @else{img class="w-24 h-24 object-cover rounded-full" src=(src) alt=(field(v,"name"));}
        },
    )
}
pub(super) async fn settings(Extension(auth): Extension<Auth>, h: HeaderMap) -> Result<Response> {
    let c = auth.config()?;
    let a = match c.actor(&h).await {
        Ok(a) => a,
        Err(Failure(StatusCode::UNAUTHORIZED, _)) => return Ok(login()),
        Err(e) => return Err(e),
    };
    let v = info(&c.db, a.id, true).await?;
    Ok(layout::page("/profile","个人资料 · MindStack",html!{
 div class="min-h-screen bg-[#FAFAF8] pt-28 pb-20 px-4"{
 div class="max-w-3xl mx-auto"{
 div class="flex flex-wrap items-center gap-4 mb-8"{(avatar(&v))
 div class="flex-1"{h1 class="font-black text-2xl"{(field(&v,"name"))}p class="text-gray-500 text-sm"{(field(&v,"email"))}}
 a href="/shop" class="text-blue-600 text-sm font-bold"{(v["points"])" 积分"}
 a href=(format!("/profile/{}",a.id)) class=(BUTTON){"查看主页"}}
 form id="settings" data-actor=(a.id) class="bg-white p-6 rounded-2xl border border-gray-100"{
 h2 class="text-xl font-black mb-6"{"个人资料"}(crate::admin::media::control("avatar","更换头像"))
 div class="grid sm:grid-cols-2 gap-4"{
 @for(k,title,n)in[("name","昵称",30),("title","职位",100),("phone","手机号",20),("location","所在地",100),("motto","个性签名",100),("website","个人网站",500),("github_url","GitHub",500),("twitter_url","Twitter",500),("avatar","头像地址",2000),("tech_stack","技术栈",3000)]{
 label class="text-sm font-bold"{(title)
 input class=(FORM) name=(k) maxlength=(n) required[k=="name"] value=(if k=="tech_stack"{rows(&v[k]).iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")}else{field(&v,k).into()});}
 }
 }
 label class="block my-4 text-sm font-bold"{"个人简介" textarea name="bio" class=(FORM) rows="4" maxlength="200"{(field(&v,"bio"))}}
 div class="flex items-center justify-between gap-4"{p role="status" class="text-sm"{}button class=(BUTTON) type="submit"{"保存修改"}}
 }
 }
 }
 })?.into_response())
}
pub(super) async fn profile(
    State(db): State<PgPool>,
    uri: Uri,
    Param(params): Param<std::collections::HashMap<String, String>>,
) -> Result<Response> {
    let about = uri.path() == "/projects";
    let uid = if about {
        1
    } else {
        params
            .get("userId")
            .and_then(|v| v.parse::<i32>().ok())
            .filter(|&n| n > 0)
            .ok_or_else(missing)?
    };
    let mut v = match info(&db, uid, false).await {
        Ok(v) => v,
        Err(Failure(StatusCode::NOT_FOUND, _)) if about => json!({}),
        Err(e) => return Err(e),
    };
    if about {
        for (k, val) in [
            ("name", "Xavier"),
            ("title", "全栈工程师 / AI Agent开发"),
            ("location", "China"),
            (
                "bio",
                "专注于构建具有极致性能与美感的 Web 应用。梦想是构建AGI智能系统。",
            ),
            ("github_url", "https://github.com/Xavier7776"),
        ] {
            if field(&v, k).is_empty() {
                v[k] = json!(val)
            }
        }
    }
    let posts = if about {
        data::posts(&db, None, Some(2), 0, false).await?
    } else {
        views::authors_posts(&db, uid).await?
    };
    let name = field(&v, "name");
    let gallery = if about {
        data::list(&db, "getAllGalleryImages").await?
    } else {
        Value::Null
    };
    Ok(layout::page(uri.path(),&format!("{name} · 个人主页"),html!{
 div class="max-w-5xl mx-auto pt-32 pb-24 px-6"{
 section class="flex items-center flex-wrap gap-6 mb-12"{
 (avatar(&v))
 div style="flex:1;min-width:220px"{h1 class="text-4xl font-black tracking-tight mb-2"{(name)}p class="text-blue-600 font-bold"{(field(&v,"title"))}
 p class="my-4 text-gray-600"{(field(&v,"bio"))}
 div class="flex flex-wrap gap-3 text-sm text-gray-500"{(field(&v,"location"))@for(k,label)in[("github_url","GitHub"),("twitter_url","Twitter"),("website","个人网站")]{@if let Some(href)=v[k].as_str(){a href=(href) target="_blank" rel="noopener noreferrer" class="hover:text-blue-600"{(label)" ↗"}}}}
 }
 }
 @if !field(&v,"motto").is_empty(){blockquote class="my-8 text-lg"{(field(&v,"motto"))}}
 div class="flex flex-wrap gap-2 mb-8"{@for tag in rows(&v["tech_stack"]){span class="px-3 py-1 rounded-lg bg-blue-50 text-blue-600 text-xs font-bold"{(tag.as_str().unwrap_or_default())}}}
 h2 class="text-2xl font-black mb-6"{(if about{"最新文章"}else{"发表的文章"})}
 div class="grid sm:grid-cols-2 gap-5 mb-12"{@for p in posts{a class="bg-white p-6 rounded-2xl border hover:shadow-md transition-all" href=(format!("/blog/{}",segment(field(&p,"slug")))){
 h3 class="font-bold mb-2"{(field(&p,"title"))}p class="text-sm text-gray-500"{(field(&p,"excerpt"))}
 }}}
 @if about{
 a href="/gallery" class="flex items-center gap-2 text-2xl font-black mb-6"{"视觉存档"(icon("arrow-up-right","w-5 h-5"))}
 div class="grid grid-cols-2 md:grid-cols-4 gap-4 mb-12"{@for photo in rows(&gallery).iter().take(4){
 img class="rounded-xl aspect-square object-cover w-full" loading="lazy" src=(media(field(photo,"url"))) alt=(field(photo,"title"));}
 }
 form id="contact" class="bg-white p-8 rounded-2xl border space-y-4"{h2 class="text-2xl font-black"{"联系我"}
 input class=(FORM) name="name" required maxlength="60" placeholder="你的名字";
 input class=(FORM) name="email" required maxlength="254" type="email" placeholder="邮箱地址";
 textarea class=(FORM) name="message" required rows="6" maxlength="10000" placeholder="留言内容"{}
 button class=(BUTTON) type="submit"{"发送消息"}p role="status"{}}
 }
 }
 })?.into_response())
}
