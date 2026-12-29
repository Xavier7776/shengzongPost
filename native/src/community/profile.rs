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

    let counts = account::social::execute(&c.db, "getFollowCounts", &json!([a.id])).await?;
    let sections = [
        ("account", "个人资料", "user"),
        ("security", "账户安全", "shield-check"),
        ("preferences", "功能偏好", "settings"),
        ("appearance", "外观显示", "palette"),
    ];
    let tabs = |mobile: bool| {
        html! {@for (key,label,symbol) in sections{
            button type="button" data-settings-tab=(key) aria-pressed=(key=="account") data-on=(if mobile{"flex flex-col items-center gap-1 px-3 py-1 rounded-xl transition-colors text-indigo-600"}else{"w-full flex items-center gap-3 px-4 py-3 rounded-2xl transition-all duration-200 group bg-white shadow-sm text-indigo-600 ring-1 ring-slate-200"}) data-off=(if mobile{"flex flex-col items-center gap-1 px-3 py-1 rounded-xl transition-colors text-slate-400"}else{"w-full flex items-center gap-3 px-4 py-3 rounded-2xl transition-all duration-200 group text-slate-500 hover:bg-slate-100"}) class=(match (mobile,key=="account"){(true,true)=>"flex flex-col items-center gap-1 px-3 py-1 rounded-xl transition-colors text-indigo-600",(true,false)=>"flex flex-col items-center gap-1 px-3 py-1 rounded-xl transition-colors text-slate-400",(false,true)=>"w-full flex items-center gap-3 px-4 py-3 rounded-2xl transition-all duration-200 group bg-white shadow-sm text-indigo-600 ring-1 ring-slate-200",_=>"w-full flex items-center gap-3 px-4 py-3 rounded-2xl transition-all duration-200 group text-slate-500 hover:bg-slate-100"}){
                (icon(symbol,if mobile{"w-5 h-5"}else{"w-5 h-5 flex-shrink-0 text-indigo-600"}))span class=(if mobile{"text-[10px] font-bold"}else{"font-semibold text-sm"}){(label)}
                @if !mobile{div class="ml-auto w-1.5 h-1.5 bg-indigo-600 rounded-full" hidden[key!="account"]{}}
            }
        }}
    };
    let name = field(&v, "name");
    Ok(layout::page("/profile","个人资料 · MindStack",html!{
    div class="min-h-screen bg-slate-50 pt-24 pb-12 px-0 md:px-8 font-sans antialiased text-slate-900"{div class="w-full max-w-5xl mx-auto bg-white md:rounded-[32px] shadow-[0_20px_50px_rgba(0,0,0,0.05)] border-0 md:border border-white flex flex-col md:flex-row overflow-hidden md:min-h-[700px]"{
        div class="md:hidden flex items-center justify-between px-6 py-4 border-b border-slate-100 bg-white/80 backdrop-blur-md sticky top-0 z-20"{div class="flex items-center gap-2"{div class="w-8 h-8 bg-indigo-600 rounded-lg flex items-center justify-center shadow-lg shadow-indigo-100"{(icon("settings","text-white w-4 h-4"))}span class="font-extrabold text-lg tracking-tight text-slate-800"{"设置"}}
            button class="p-2 text-slate-400" data-settings-menu="" aria-label="打开设置菜单"{(icon("menu","w-5 h-5"))}}
        aside class="hidden md:flex w-60 bg-slate-50/50 border-r border-slate-100 flex-col p-6"{div class="flex items-center gap-3 mb-10 px-2"{div class="w-8 h-8 bg-indigo-600 rounded-lg flex items-center justify-center shadow-lg shadow-indigo-100"{(icon("settings","text-white w-4 h-4"))}span class="font-extrabold text-lg tracking-tight text-slate-800"{"控制台"}}
            nav class="flex-1 space-y-1.5"{(tabs(false))}
            div class="pt-6 mt-6 border-t border-slate-100"{button class="w-full flex items-center gap-3 px-4 py-3 rounded-2xl text-rose-500 hover:bg-rose-50 transition-colors" data-logout=""{(icon("log-out","w-5 h-5"))span class="font-semibold text-sm"{"退出登录"}}}}
        main class="flex-1 overflow-y-auto bg-white p-6 md:p-10 pb-28 md:pb-10"{
        header class="flex flex-col md:flex-row justify-between items-start md:items-end mb-8 gap-4"{div{h2 id="settings-heading" class="text-2xl md:text-3xl font-bold text-slate-800"{"个人资料"}p class="text-slate-400 mt-1 text-sm"{"管理你的账户信息与使用偏好"}}
        button type="submit" form="settings" id="settings-save" class="w-full md:w-auto flex items-center justify-center gap-2 bg-indigo-600 hover:bg-indigo-700 text-white px-6 py-3 rounded-xl font-bold text-sm transition-all shadow-lg shadow-indigo-100 active:scale-95 disabled:opacity-60"{(icon("save","w-4 h-4"))"保存更改"}}
        form id="settings" data-settings-page="account" data-actor=(a.id) class="space-y-10"{
            section class="flex flex-col sm:flex-row items-center sm:items-start gap-6 pb-8 border-b border-slate-100"{
            div class="relative group flex-shrink-0" data-media=""{
                a href=(format!("/profile/{}",a.id)) title="查看主页" class="w-24 h-24 rounded-[28px] overflow-hidden bg-gradient-to-tr from-indigo-100 to-slate-100 flex items-center justify-center"{
                @if let Some(src)=v["avatar"].as_str(){img src=(src) alt=(name) class="w-full h-full object-cover";}
                @else{span class="text-indigo-400 text-3xl font-black"{(name.chars().next().unwrap_or('?').to_uppercase().to_string())}}}
                label for="profile-photo" class="absolute -bottom-2 -right-2 bg-white p-2 rounded-xl shadow-lg border border-slate-100 text-slate-500 hover:text-indigo-600 transition-colors disabled:opacity-60" title="更换头像" style="cursor:pointer"{(icon("camera","w-4 h-4"))}
                input id="profile-photo" data-asset="avatar" type="file" accept="image/jpeg,image/png,image/webp" hidden;
                input name="avatar" type="hidden" value=(field(&v,"avatar"));
                small role="status" class="absolute top-full text-xs text-slate-500"{}
            }
            div class="text-center sm:text-left"{p class="font-bold text-slate-800"{(name)}p class="text-sm text-slate-400 mt-0.5"{(field(&v,"email"))}p class="text-xs text-slate-300 mt-2"{"支持 JPG / PNG / WebP，最大 5MB"}
            div class="flex flex-wrap items-center gap-x-5 gap-y-2 mt-3 justify-center sm:justify-start"{
                @for (key,label) in [("followers","粉丝"),("following","关注")]{
                a class="flex items-center gap-1.5 hover:opacity-70 transition-opacity" href=(format!("/profile/{}?tab={key}",a.id)){span class="text-sm font-black text-slate-800"{(counts[key])}span class="text-xs text-slate-400"{(label)}}}
                a class="flex items-center gap-1.5 hover:opacity-70 transition-opacity" href="/shop"{(icon("star","w-3.5 h-3.5 text-amber-400 fill-amber-400 flex-shrink-0"))span class="text-sm font-black text-amber-700 whitespace-nowrap tabular-nums"{(v["points"])}span class="text-xs text-slate-400"{"积分"}}}}
            }
            section class="grid grid-cols-1 md:grid-cols-2 gap-6"{
                div class="space-y-1.5"{label for="settings-name" class="text-xs font-bold text-slate-400 uppercase tracking-wider ml-1"{"昵称 " span class="text-red-400"{"*"}}input class="w-full px-5 py-3 bg-slate-50/60 border border-slate-100 rounded-2xl focus:bg-white focus:ring-4 focus:ring-indigo-500/10 focus:border-indigo-400 transition-all outline-none text-sm" id="settings-name" name="name" maxlength="30" required placeholder="你的显示名称" value=(name);}
                div class="space-y-1.5"{label class="text-xs font-bold text-slate-300 uppercase tracking-wider ml-1"{"邮箱（不可修改）"}div class="w-full px-5 py-3 bg-slate-50 border border-slate-100 rounded-2xl flex items-center cursor-not-allowed"{span class="text-sm text-slate-400 truncate"{(field(&v,"email"))}(icon("globe","ml-auto flex-shrink-0 w-4 h-4 text-slate-200"))}}
                div class="space-y-1.5"{label for="settings-phone" class="text-xs font-bold text-slate-400 uppercase tracking-wider ml-1"{"手机号"}input class="w-full px-5 py-3 bg-slate-50/60 border border-slate-100 rounded-2xl focus:bg-white focus:ring-4 focus:ring-indigo-500/10 focus:border-indigo-400 transition-all outline-none text-sm" id="settings-phone" name="phone" maxlength="20" placeholder="选填" value=(field(&v,"phone"));}
                div class="col-span-1 md:col-span-2 space-y-1.5"{label for="settings-bio" class="text-xs font-bold text-slate-400 uppercase tracking-wider ml-1"{"个人简介"}textarea class="w-full px-5 py-4 bg-slate-50/60 border border-slate-100 rounded-2xl focus:bg-white focus:ring-4 focus:ring-indigo-500/10 focus:border-indigo-400 transition-all outline-none resize-none text-sm leading-relaxed" rows="4" id="settings-bio" maxlength="200" placeholder="介绍一下自己（选填）" name="bio"{(field(&v,"bio"))}
                    p id="bio-count" class="text-xs text-slate-300 text-right"{(field(&v,"bio").encode_utf16().count())"/200"}}
            }
            section class="grid grid-cols-1 md:grid-cols-2 gap-6"{
                div class="space-y-1.5"{label for="settings-title" class="text-xs font-bold text-slate-400 uppercase tracking-wider ml-1"{"职位"}input class="w-full px-5 py-3 bg-slate-50/60 border border-slate-100 rounded-2xl focus:bg-white focus:ring-4 focus:ring-indigo-500/10 focus:border-indigo-400 transition-all outline-none text-sm" name="title" maxlength="100" id="settings-title" placeholder="如：全栈工程师" value=(field(&v,"title"));}
                div class="space-y-1.5"{label for="settings-motto" class="text-xs font-bold text-slate-400 uppercase tracking-wider ml-1"{"个性签名"}div class="relative"{(icon("quote","absolute left-4 top-1/2 -translate-y-1/2 w-4 h-4 text-slate-300"))input class="w-full pl-10 pr-5 py-3 bg-slate-50/60 border border-slate-100 rounded-2xl focus:bg-white focus:ring-4 focus:ring-indigo-500/10 focus:border-indigo-400 transition-all outline-none text-sm" name="motto" id="settings-motto" maxlength="100" placeholder="写一句话介绍自己" value=(field(&v,"motto"));}}
            }
            section class="grid grid-cols-1 md:grid-cols-2 gap-6"{
            @for (key,label,sym,ph) in [("location","所在地","map-pin","如：北京"),("website","个人网站","link-2","https://your-site.com"),("github_url","GitHub","github","https://github.com/username"),("twitter_url","Twitter / X","twitter","https://x.com/username")]{
                div class="space-y-1.5"{label for=(format!("settings-{key}")) class="text-xs font-bold text-slate-400 uppercase tracking-wider ml-1"{(label)}div class="relative"{(icon(sym,"absolute left-4 top-1/2 -translate-y-1/2 w-4 h-4 text-slate-300"))
                    input class="w-full pl-10 pr-5 py-3 bg-slate-50/60 border border-slate-100 rounded-2xl focus:bg-white focus:ring-4 focus:ring-indigo-500/10 focus:border-indigo-400 transition-all outline-none text-sm" id=(format!("settings-{key}")) name=(key) maxlength=(if key=="location"{100}else{500}) placeholder=(ph) value=(field(&v,key));}}
            }}
            section class="space-y-3"{label for="stack-input" class="text-xs font-bold text-slate-400 uppercase tracking-wider ml-1"{"技术栈"}
            div class="flex gap-2"{input id="stack-input" class="flex-1 px-5 py-3 bg-slate-50/60 border border-slate-100 rounded-2xl focus:bg-white focus:ring-4 focus:ring-indigo-500/10 focus:border-indigo-400 transition-all outline-none text-sm" maxlength="30" placeholder="输入技术标签，按回车添加";button type="button" id="stack-add" title="添加标签" class="px-4 py-3 bg-slate-100 hover:bg-slate-200 rounded-2xl transition-colors flex-shrink-0"{(icon("plus","w-4 h-4 text-slate-500"))}}
            input name="tech_stack" type="hidden" id="stack-value" value=(rows(&v["tech_stack"]).iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "));
            div id="stack-tags" class="flex flex-wrap gap-2" hidden{}
            p id="stack-count" class="text-xs text-slate-300"{(rows(&v["tech_stack"]).len())"/30"}}
            p class="fixed bottom-10 right-10 text-sm font-bold text-indigo-600" role="status" id="settings-result"{}
        }
        section data-settings-page="appearance" hidden class="space-y-4"{
            (avatar(&v))a href="/shop" class="block text-indigo-600 font-bold"{"外观与装备"}
            a href=(format!("/profile/{}",a.id)) class="block text-indigo-600 font-bold"{"查看主页"}}
        section data-settings-page="preferences" hidden class="space-y-4"{
            label class="block"{input type="checkbox" id="pref-bookmarks";" 显示文章收藏按钮"}
            label class="block"{input type="checkbox" id="pref-likes";" 显示文章点赞按钮"}}
        section data-settings-page="security" hidden class="space-y-4"{
         button class=(BUTTON) data-social="code"{"发送修改密码验证码"}
 form id="profile-password" hidden class="space-y-3"{
 input class=(FORM) id="pw-token" placeholder="6 位验证码" autocomplete="one-time-code" required pattern="[0-9]{6}";
 input class=(FORM) id="pw-next" placeholder="新密码，至少 12 位" autocomplete="new-password" required type="password" minlength="12";
 input class=(FORM) id="pw-confirm" placeholder="再次输入新密码" autocomplete="new-password" required type="password";
 button class=(BUTTON) type="submit"{"确认修改"}}
p id="social-status" role="status"{}
        }
        nav class="md:hidden flex bg-white border-t border-slate-100 px-2 py-3 fixed bottom-0 left-0 right-0 z-30 justify-around shadow-[0_-4px_20px_rgba(0,0,0,0.05)]"{(tabs(true))}
        }
    }}
    })?.into_response())
}
pub(super) async fn profile(
    State(db): State<PgPool>,
    uri: Uri,
    Param(params): Param<std::collections::HashMap<String, String>>,
    auth: Option<Extension<Auth>>,
    h: HeaderMap,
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
        return super::about::about_page(&db, &v).await;
    }
    let config = auth.as_ref().and_then(|e| e.0.config().ok());
    let me = if let Some(c) = config {
        c.actor(&h).await.ok().map(|a| a.id)
    } else {
        None
    };
    let own = me == Some(uid);
    let q = routes::params(uri.query().map(str::to_owned));
    let tab = match field(&q, "tab") {
        t @ ("followers" | "following" | "likes") => t,
        t @ ("bookmarks" | "history") if own => t,
        _ => "posts",
    };
    let counts = account::social::execute(&db, "getFollowCounts", &json!([uid])).await?;
    let posts = if tab == "posts" {
        views::authors_posts(&db, uid).await?
    } else if tab == "history" {
        vec![]
    } else {
        let op = match tab {
            "bookmarks" => "getUserBookmarks",
            "followers" => "getFollowers",
            "following" => "getFollowing",
            _ => "getUserLikedPosts",
        };
        let pool = if tab == "bookmarks" {
            &config.ok_or_else(session::denied)?.db
        } else {
            &db
        };
        rows(&account::social::execute(pool, op, &json!([uid])).await?).to_vec()
    };
    let name = field(&v, "name");

    let pic = |mobile: bool| {
        html! {div class=(if mobile{"ring-4 ring-white rounded-full"}else{"ring-3 ring-white rounded-full"}){div class=(if mobile{"rounded-full overflow-hidden flex-shrink-0 w-20 h-20"}else{"rounded-full overflow-hidden flex-shrink-0 w-16 h-16"}){
            @if let Some(src)=v["avatar"].as_str(){img class="w-full h-full object-cover" src=(src) alt=(name);}
            @else{div class=(if mobile{"w-full h-full flex items-center justify-center bg-blue-600"}else{"w-full h-full flex items-center justify-center bg-blue-600"}){span class=(if mobile{"font-black text-white text-2xl"}else{"font-black text-white text-xl"}){(name.chars().next().unwrap_or('?').to_uppercase().to_string())}}}
        }}}
    };
    let action = html! {@if own{a class=(BUTTON) href="/profile"{"编辑资料"}}@else{button class="flex items-center gap-2 px-4 py-2 text-sm font-bold rounded-xl transition-all duration-200 disabled:opacity-60 bg-blue-600 text-white hover:bg-blue-700" data-social="follow" data-target=(uid){(icon("user-plus","w-3.5 h-3.5"))span{"关注"}}}};
    let details = html! {div class="mt-4 space-y-1.5"{
        @if !field(&v,"location").is_empty(){div class="flex items-center gap-1.5 text-xs text-gray-400"{(icon("map-pin","w-3.5 h-3.5 flex-shrink-0"))span{(field(&v,"location"))}}}
        @for (key,symbol) in [("website","link-2"),("github_url","github"),("twitter_url","twitter")]{
            @if let Some(link)=v[key].as_str(){a class="flex items-center gap-1.5 text-xs text-blue-500 hover:underline" href=(link) rel="noopener noreferrer" target="_blank"{(icon(symbol,"w-3.5 h-3.5 flex-shrink-0"))span class="truncate"{(link.split_once("://").map(|(_,s)|s).unwrap_or(link))}}}}
        @if own{a class="text-xs text-blue-600" href="/shop"{"积分商城"}}
    }};
    let post_count = if tab == "posts" {
        posts.len()
    } else {
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM posts WHERE published AND author_id=$1")
            .bind(uid)
            .fetch_one(&db)
            .await? as usize
    };
    let content = |mobile: bool| {
        html! {
            div class=(if mobile{"flex gap-1 bg-white border border-gray-100 rounded-2xl p-1"}else{"flex border-b border-gray-100 px-2"}){
                @for (key,label,symbol) in [("posts","文章","file-text"),("likes","点赞","heart"),("bookmarks","收藏夹","bookmark"),("history","浏览记录","history")]{
                    @if own||matches!(key,"posts"|"likes"){
                    a href=(format!("?tab={key}")) class=(if mobile{if key==tab{"flex-1 py-2 text-xs font-black rounded-xl transition-colors bg-blue-600 text-white"}else{"flex-1 py-2 text-xs font-black rounded-xl transition-colors text-gray-400 hover:text-gray-700"}}else if key==tab{"flex items-center gap-1.5 px-4 py-4 text-sm font-bold border-b-2 transition-colors border-blue-600 text-blue-600"}else{"flex items-center gap-1.5 px-4 py-4 text-sm font-bold border-b-2 transition-colors border-transparent text-gray-500 hover:text-gray-700"}){
                    @if !mobile{(icon(symbol,"w-4 h-4"))}(label)}}}}
            div class=(if mobile{"contents"}else{"min-h-[300px]"}) data-public-list="" data-collapsed{
            @if tab=="history"{div data-own-history="" class="space-y-3"{"还没有浏览记录"}}
            @else if matches!(tab,"following"|"followers"){h2 class="text-xl font-black m-4"{(if tab=="following"{"关注列表"}else{"粉丝列表"})}}
            @if posts.is_empty()&&tab!="history"{div class="flex flex-col items-center justify-center py-20 text-gray-300"{(icon(if tab=="likes"{"heart"}else{"file-text"},"w-10 h-10 mb-3"))p class="text-sm font-bold"{(match tab{"posts"=>"还没有发布任何文章","likes"=>"还没有点赞任何文章",_=>"暂无记录"})}}}
            @for (i,p) in posts.iter().enumerate(){
                @if matches!(tab,"following"|"followers"){a class="block bg-white p-6 border-b border-gray-100" href=(format!("/profile/{}",p["id"])){strong{(field(p,"name"))}@if p["isMutual"]==true{" · 互相关注"}p{(field(p,"bio"))}}}
                @else{
                @let date=field(p,"created_at").get(..10).unwrap_or_default().replace('-',"/");
                @let minutes=p["read_time"].as_u64().unwrap_or_else(||field(p,"excerpt").chars().count().div_ceil(300).max(1) as u64);
                a href=(format!("/blog/{}",segment(field(p,"slug")))) class=(if mobile{"block bg-white border border-gray-100 rounded-2xl p-5 hover:shadow-md transition-shadow group"}else{"block px-6 py-5 border-b border-gray-100 last:border-b-0 hover:bg-gray-50/60 transition-colors group"}) data-more-post[i>=5]{
                    h3 class=(if mobile{"text-sm font-black text-gray-900 group-hover:text-blue-600 transition-colors leading-snug"}else{"text-[15px] font-bold text-gray-900 group-hover:text-blue-600 transition-colors leading-snug"}){(field(p,"title"))}
                    @if !field(p,"excerpt").is_empty(){p class=(if mobile{"text-xs text-gray-500 mt-1.5 line-clamp-2 leading-relaxed"}else{"text-sm text-gray-500 mt-1.5 line-clamp-2 leading-relaxed"}){(field(p,"excerpt"))}}
                    div class=(if mobile{"flex items-center justify-between mt-3 pt-3 border-t border-gray-50"}else{"flex items-center justify-between mt-3"}){
                        @if mobile{span class="text-[10px] text-gray-400"{(date)}}@else{div class="flex items-center gap-3 text-xs text-gray-400"{span{(date)}span class="flex items-center gap-1"{(icon("clock","w-3 h-3"))(minutes)" 分钟"}}}
                        div class=(if mobile{"flex items-center gap-3 text-[10px] text-gray-400"}else{"flex items-center gap-4 text-xs text-gray-400"}){@for (metric,symbol) in [("reactions","heart"),("comments","message-circle")]{
                            @if p[metric].as_u64().unwrap_or_default()>0{span class="flex items-center gap-1"{(icon(symbol,"w-3 h-3"))(p[metric])}}}}
                    }
                }}
            }
            @if matches!(tab,"posts"|"likes"|"bookmarks")&&posts.len()>5{button class=(if mobile{"w-full py-3 bg-white border border-gray-100 rounded-2xl text-sm font-bold text-blue-600 hover:bg-blue-50/60 transition-colors flex items-center justify-center gap-1.5"}else{"w-full py-4 text-sm font-bold text-blue-600 hover:bg-blue-50/60 transition-colors flex items-center justify-center gap-1.5"}) data-expand-list="" aria-expanded="false" data-label=(format!("显示更多（{} 篇）",posts.len()-5)){span{"显示更多（"(posts.len()-5)" 篇）"}(icon("chevron-down","w-4 h-4 transition-transform"))}}
            }
        }
    };
    Ok(layout::page(uri.path(),&format!("{name} · 个人主页"),html!{
    style{(maud::PreEscaped("[data-collapsed]>[data-more-post]{display:none}[data-expand-list][aria-expanded=true] svg{transform:rotate(180deg)}[data-public-list].contents>a,[data-public-list].contents>button{margin-top:.75rem}"))}
    p id="social-status" role="status" class="fixed bottom-6 left-1/2 z-50 bg-white rounded-xl" style="transform:translateX(-50%)"{}
    div class="hidden md:block min-h-screen bg-[#F3F4F6] pt-20 pb-16"{div class="max-w-5xl mx-auto w-full px-6 flex gap-7 items-start"{
        aside class="w-64 flex-shrink-0 sticky top-24 space-y-4"{div class="bg-white rounded-2xl overflow-hidden shadow-sm border border-gray-100"{div class="h-20 bg-gradient-to-br from-blue-500 via-indigo-500 to-purple-600"{}div class="px-5 pb-5"{div class="flex items-end justify-between -mt-8 mb-3"{(pic(false))(action.clone())}
            h1 class="text-base font-black text-gray-900 leading-tight"{(name)}p class="text-xs text-gray-400 mt-0.5"{"@"(name.to_lowercase().split_whitespace().collect::<Vec<_>>().join("_"))}
            @if !field(&v,"title").is_empty(){p class="text-xs font-semibold text-blue-600 mt-1"{(field(&v,"title"))}}
            @if !field(&v,"motto").is_empty(){p class="text-xs text-gray-500 mt-1 italic flex items-center gap-1"{(icon("quote","w-3 h-3 text-gray-300 flex-shrink-0"))(field(&v,"motto"))}}
            @if !field(&v,"bio").is_empty(){p class="text-xs text-gray-600 mt-3 leading-relaxed whitespace-pre-wrap"{(field(&v,"bio"))}}
            (details.clone())
            div class="flex flex-wrap items-center gap-x-4 gap-y-2 mt-4 pt-4 border-t border-gray-50"{
            a href="?tab=following" class="flex flex-col hover:opacity-70 transition-opacity"{span class="text-sm font-black text-gray-900"{(counts["following"])}span class="text-[10px] text-gray-400"{"关注"}}
            a href="?tab=followers" class="flex flex-col hover:opacity-70 transition-opacity"{span class="text-sm font-black text-gray-900" data-follower-count=""{(counts["followers"])}span class="text-[10px] text-gray-400"{"粉丝"}}
            div class="flex flex-col"{span class="text-sm font-black text-gray-900"{(post_count)}span class="text-[10px] text-gray-400"{"文章"}}
            div class="flex flex-col ml-auto"{span class="flex items-center gap-1 text-sm font-black text-amber-500 whitespace-nowrap"{(icon("star","w-3.5 h-3.5 fill-amber-400 text-amber-400 flex-shrink-0"))span class="tabular-nums" id="profile-points" data-user=(uid) data-profile-score=""{"0"}}span class="text-[10px] text-gray-400"{"积分"}}
            }
        }}}
        main class="flex-1 min-w-0"{div class="bg-white rounded-2xl shadow-sm border border-gray-100 overflow-hidden"{(content(false))}}
    }}
    div class="md:hidden min-h-screen bg-[#FAFAF8] pt-24 pb-20 px-4"{div class="max-w-lg mx-auto space-y-4"{
        a href="/" class="inline-flex items-center gap-2 text-xs font-black tracking-widest text-gray-400 hover:text-gray-900 transition-colors mb-2"{(icon("arrow-left","w-3.5 h-3.5"))"返回首页"}
        div class="bg-white border border-gray-100 rounded-2xl overflow-hidden"{div class="h-24 bg-gradient-to-br from-blue-600 via-blue-500 to-indigo-600"{}div class="px-6 pb-6"{
            div class="flex items-end justify-between -mt-10 mb-4"{(pic(true))(action)}
            h1 class="text-xl font-black text-gray-900"{(name)}p class="text-sm text-gray-300 mt-2 italic"{(v["bio"].as_str().filter(|s|!s.is_empty()).unwrap_or("该用户还没有填写简介"))}
            (details)
            div class="flex items-center gap-5 mt-5 pt-5 border-t border-gray-50"{
            a href="?tab=followers" class="flex items-center gap-1.5 hover:opacity-70 transition-opacity"{(icon("users","w-3.5 h-3.5 text-gray-400"))span class="text-sm font-black text-gray-900" data-follower-count=""{(counts["followers"])}span class="text-xs text-gray-400"{"粉丝"}}
            span class="w-px h-4 bg-gray-100"{}a href="?tab=following" class="flex items-center gap-1.5 hover:opacity-70 transition-opacity"{span class="text-sm font-black text-gray-900"{(counts["following"])}span class="text-xs text-gray-400"{"关注"}}span class="w-px h-4 bg-gray-100"{}
            div class="flex items-center gap-1.5"{(icon("star","w-3.5 h-3.5 fill-amber-400 text-amber-400 flex-shrink-0"))span class="text-sm font-black text-amber-500 whitespace-nowrap tabular-nums" data-profile-score=""{"0"}span class="text-xs text-gray-400"{"积分"}}
            }
        }}
        div class="bg-white border border-gray-100 rounded-2xl overflow-hidden"{div class="flex border-b border-gray-100"{
            a href="?tab=followers" class="flex-1 flex items-center justify-center gap-2 py-3.5 text-sm font-black transition-colors text-gray-400 hover:text-gray-700"{(icon("users","w-4 h-4"))span{"粉丝 " span data-follower-count=""{(counts["followers"])}}}
            a href="?tab=following" class="flex-1 flex items-center justify-center gap-2 py-3.5 text-sm font-black transition-colors text-gray-400 hover:text-gray-700"{(icon("users","w-4 h-4"))"关注 "(counts["following"])}
            a href=(if matches!(tab,"following"|"followers"){"?tab=posts"}else{"?tab=followers"}) aria-label="切换关注列表" class="flex items-center px-4 text-gray-300 hover:text-gray-500 transition-colors"{(icon("chevron-down","w-4 h-4"))}}}
        div class="space-y-3"{(content(true))}
    }}
    })?.into_response())
}
