use super::*;
use axum::extract::RawQuery;
use layout::icon;
use maud::{Markup, html};
const CONTAINER: &str = "min-h-screen bg-[#FAFAF8] flex items-center justify-center px-4";
const INPUT: &str = "w-full border border-gray-200 rounded-xl px-4 py-3 text-sm text-gray-900 focus:outline-none focus:border-blue-400 transition-colors";
const SUBMIT: &str = "w-full bg-blue-600 hover:bg-blue-700 text-white font-black text-sm py-3 rounded-xl transition-colors disabled:opacity-60 flex items-center justify-center gap-2 mt-2";
const LABEL: &str = "text-[10px] font-black uppercase tracking-widest text-gray-400 mb-1.5 block";
fn arc() -> Markup {
    html! {h1 class="text-3xl font-black tracking-tighter text-gray-900"{"ARC" span class="text-blue-600"{"."}}}
}
fn password(id: &str, name: &str, placeholder: &str, toggle: bool) -> Markup {
    html! {div class="relative"{
        input type="password" id=(id) name=(name) required placeholder=(placeholder) class=(INPUT) autocomplete=(if id=="login-password"{"current-password"}else{"new-password"});
        @if toggle{button class="absolute right-3 top-1/2 -translate-y-1/2 text-gray-300 hover:text-gray-600" type="button" aria-label="显示密码" data-eye=(id){
            (icon("eye","w-4 h-4")) span hidden{(icon("eye-off","w-4 h-4"))}
        }}
    }}
}
fn error() -> Markup {
    html! {p hidden role="alert" class="text-red-500 text-xs font-medium bg-red-50 px-3 py-2 rounded-xl"{}}
}
fn reset() -> Markup {
    html! {dialog id="forgot" class="bg-white rounded-2xl shadow-2xl w-full max-w-sm p-7 relative m-auto backdrop:bg-black/40"{
        button type="button" data-close-reset aria-label="返回登录" class="absolute top-4 right-4 text-gray-300 hover:text-gray-600"{(icon("arrow-left","w-4 h-4"))}
        h2 class="text-lg font-black tracking-tighter text-gray-900 mb-1"{"重置密码"}
        form id="send-code" class="space-y-4 mt-4" method="post"{
            p class="text-xs text-gray-400"{"输入注册邮箱，我们将发送 6 位验证码"}
            div{label for="reset-email" class=(LABEL){"邮箱"} input id="reset-email" type="email" name="email" placeholder="your@email.com" required class=(INPUT);}
            (error())
            button class=(SUBMIT){(icon("shield-check","w-4 h-4"))"发送验证码"}
        }
        form hidden id="change-password" class="space-y-4 mt-4" method="post"{
            p class="text-xs text-gray-400"{"验证码已发至 " span id="masked" class="text-gray-600"{} "，10 分钟内有效"}
            div{label class=(LABEL) for="code"{"验证码"} input id="code" name="code" required inputmode="numeric" pattern="[0-9]{6}" maxlength="6" class=(INPUT);}
            div{label class=(LABEL) for="reset-password"{"新密码"} (password("reset-password","newPassword","至少 12 位",true))}
            div{label class=(LABEL) for="repeat-password"{"确认新密码"} (password("repeat-password","confirm","再输一遍",false))}
            (error())
            button class=(SUBMIT){"确认重置"}
            button type="button" id="resend" class="w-full text-xs text-gray-400 hover:text-gray-600 transition-colors py-1"{"重新发送验证码"}
        }
        div id="changed" hidden class="flex flex-col items-center gap-3 py-8"{
            div class="w-12 h-12 rounded-full bg-green-100 flex items-center justify-center"{(icon("check","w-6 h-6 text-green-600"))}
            p class="font-black text-gray-900"{"密码已重置"} p class="text-xs text-gray-400 text-center"{"请用新密码重新登录"}
            button type="button" data-close-reset class="mt-2 text-sm text-blue-600 font-bold hover:underline"{"返回登录"}
        }
    }}
}
fn auth(register: bool, callback: &str) -> Result<Response> {
    let title = if register { "注册" } else { "登录" };
    let content = html! {div class=(CONTAINER) id="account"{
        div class="w-full max-w-md" id="account-form"{
            div class="mb-10 text-center"{
                @if register{(arc())p class="text-gray-400 text-sm mt-2"{"创建账号，参与讨论"}}
                @else{
                    div class="flex items-center justify-center gap-2.5 mb-3"{
                        img src="/logo.png" alt="MindStack" width="36" height="36" class="rounded-full";
                        span class="text-3xl font-black tracking-tighter text-gray-900"{"Mind" span class="text-blue-600"{"Stack"}}
                    }
                    p class="text-gray-400 text-sm"{"登录以参与评论"}
                }
            }
            form method="post" id=(if register{"register"}else{"login"}) data-next=(callback) class="bg-white border border-gray-100 rounded-2xl p-8 shadow-sm space-y-4"{
                @if register{div{label for="nickname" class=(LABEL){"昵称"}input id="nickname" name="name" required maxlength="60" placeholder="你的显示名称" class=(INPUT);}}
                div{label for="account-email" class=(LABEL){"邮箱"}input id="account-email" type="email" name="email" placeholder="your@email.com" autocomplete="email" required class=(INPUT);}
                div{
                    label for=(if register{"new-password"}else{"login-password"}) class=(LABEL){"密码"}
                    @if register{(password("new-password","password","至少 12 位",false))}
                    @else{
                        (password("login-password","password","••••••",true))
                        div class="flex justify-end mt-1.5"{button id="open-reset" type="button" class="text-[10px] font-bold text-blue-500 hover:text-blue-700 transition-colors"{"忘记密码？"}}
                    }
                }
                @if register{div{label for="repeat-password" class=(LABEL){"确认密码"} (password("repeat-password","confirm","再输一遍",false))}}
                (error())
                button class=(SUBMIT) type="submit"{span hidden{(icon("loader-circle","w-4 h-4 animate-spin"))}(title)}
            }
            p class="text-center text-sm text-gray-400 mt-6"{
                (if register{"已有账号？"}else{"还没有账号？"})
                a class="text-blue-600 font-bold hover:underline ml-1" href=(if register{"/login"}else{"/register"}){(if register{"登录"}else{"注册"})}
            }
        }
        @if register{
            div hidden id="registered" class="w-full max-w-md text-center"{
                div class="mb-8"{(arc())}
                div class="bg-white border border-gray-100 rounded-2xl p-10 shadow-sm"{
                    div class="flex justify-center mb-6"{(icon("mail","w-12 h-12 text-blue-500"))}
                    h2 class="text-xl font-black text-gray-900 mb-3"{"验证邮件已发送"}
                    p class="text-sm text-gray-500 leading-relaxed mb-2"{"请前往 " strong id="address" class="text-gray-700"{} " 查收验证邮件，点击邮件中的链接激活账号。"}
                    p class="text-xs text-gray-400 mb-8"{"链接 24 小时内有效，记得检查垃圾邮件文件夹。"}
                    a href="/login" class="inline-block text-sm font-bold text-blue-600 hover:underline"{"已验证？去登录 →"}
                }
            }
        }@else{(reset())}
    }};
    Ok(layout::page(
        if register { "/register" } else { "/login" },
        title,
        content,
    )?
    .into_response())
}
pub async fn register() -> Result<Response> {
    auth(true, "/")
}
pub async fn login(RawQuery(q): RawQuery) -> Result<Response> {
    let params = routes::params(q);
    let url = field(&params, "callbackUrl");
    let local = url.starts_with('/')
        && !url.starts_with("//")
        && !url.contains('\\')
        && !url.chars().any(char::is_control);
    auth(false, if local { url } else { "/" })
}
pub async fn verify(RawQuery(q): RawQuery) -> Result<Response> {
    let (name, color, title, desc, url, label) = match field(&routes::params(q), "status") {
        "success" => (
            "circle-check",
            "text-green-500",
            "邮箱验证成功",
            "你的账号已激活，现在可以登录了。",
            "/login",
            "去登录",
        ),
        "already" => (
            "circle-check",
            "text-blue-500",
            "已经验证过了",
            "该邮箱已完成验证，直接登录即可。",
            "/login",
            "去登录",
        ),
        "expired" => (
            "refresh-cw",
            "text-yellow-500",
            "链接已过期",
            "验证链接 24 小时内有效，此链接已失效。请重新注册或联系管理员。",
            "/register",
            "重新注册",
        ),
        "error" => (
            "circle-alert",
            "text-red-500",
            "验证出错",
            "服务器出现错误，请稍后重试或联系管理员。",
            "/",
            "返回首页",
        ),
        _ => (
            "circle-x",
            "text-red-500",
            "链接无效",
            "验证链接格式有误，请检查邮件中的链接是否完整。",
            "/register",
            "重新注册",
        ),
    };
    let markup = html! {div class=(CONTAINER){div class="w-full max-w-md text-center"{
        div class="mb-8"{(arc())}
        div class="bg-white border border-gray-100 rounded-2xl p-10 shadow-sm"{
            div class="flex justify-center mb-6"{(icon(name,&format!("w-12 h-12 {color}")))}
            h2 class="text-xl font-black text-gray-900 mb-3"{(title)}
            p class="text-sm text-gray-500 leading-relaxed mb-8"{(desc)}
            a href=(url) class="inline-block bg-blue-600 hover:bg-blue-700 text-white font-black text-sm px-8 py-3 rounded-xl transition-colors"{(label)}
        }
    }}};
    Ok(layout::page("/verify", title, markup)?.into_response())
}

pub async fn menu(Extension(auth): Extension<Auth>, h: HeaderMap) -> Result<Response> {
    let Some(c) = auth.0 else {
        return Ok(StatusCode::NO_CONTENT.into_response());
    };
    let actor = match c.actor(&h).await {
        Ok(a) => a,
        Err(Failure(StatusCode::UNAUTHORIZED, _)) => {
            return Ok(StatusCode::NO_CONTENT.into_response());
        }
        Err(e) => return Err(e),
    };
    let (frame,cursor):(Option<String>,Option<Value>)=sqlx::query_as("SELECT f.css_key,to_jsonb(e) FROM users u LEFT JOIN avatar_frames f ON f.id=u.equipped_frame AND f.enabled LEFT JOIN cursor_effects e ON e.id=u.equipped_cursor_effect AND e.enabled WHERE u.id=$1")
        .bind(actor.id).fetch_one(&c.db).await?;
    let name = field(&actor.user, "name");
    let avatar = field(&actor.user, "image");
    let profile = format!("/profile/{}", actor.id);
    let badge = html! {@if actor.admin{span class="text-blue-600 text-xs font-bold"{"管理员"}}};
    let markup = html! {
        div class="relative" data-menu data-cursor=[cursor.map(|v|v.to_string())]{
            button aria-label="账号菜单" aria-expanded="false" data-toggle-menu class="flex items-center gap-2 group"{
                (shop::decorated(frame.as_deref().unwrap_or_default(),html!{div class="w-8 h-8 rounded-full overflow-hidden flex-shrink-0 ring-2 ring-transparent group-hover:ring-blue-500 transition-all duration-200"{
                    @if !avatar.is_empty(){img src=(avatar) alt=(name) width="32" height="32" class="w-full h-full object-cover";}
                    @else{div class="w-full h-full bg-blue-600 flex items-center justify-center"{span class="text-white text-xs font-black"{(name.chars().next().unwrap_or('U').to_uppercase().to_string())}}}
                }}))
                span class="hidden lg:flex items-center gap-1.5 transition-colors duration-200 text-gray-600"{span class="max-w-14 truncate text-xs font-bold"{(name)}(badge)}
                (icon("chevron-down","w-3 h-3 text-gray-300"))
            }
            div hidden data-dropdown class="absolute right-0 top-full mt-3 w-52 bg-white rounded-2xl border border-gray-100 shadow-xl shadow-gray-200/60 overflow-hidden z-50"{
                div class="px-4 py-3 border-b border-gray-50"{
                    div class="flex items-center gap-2 flex-wrap"{p class="text-sm font-black text-gray-900 truncate"{(name)}(badge)}
                    p class="text-xs text-gray-400 truncate mt-0.5"{(field(&actor.user,"email"))}
                }
                div class="py-1.5"{
                    @for (path,symbol,title) in [(profile.as_str(),"user","个人主页"),("/profile","pen-line","编辑资料"),("/dashboard","pen-line","编辑中心"),("/admin","layout-dashboard","管理后台"),("/shop","shopping-bag","积分商城")]{
                        @if path!="/admin"||actor.admin{
                            a href=(path) class=(if path=="/admin"{"flex items-center gap-3 px-4 py-2.5 text-sm font-bold text-blue-600 hover:bg-blue-50 transition-colors"}else{"flex items-center gap-3 px-4 py-2.5 text-sm text-gray-600 hover:bg-gray-50 hover:text-gray-900 transition-colors"}){
                                (icon(symbol,"w-4 h-4")) (title)
                            }
                        }
                    }
                    button data-logout class="w-full flex items-center gap-3 px-4 py-2.5 text-sm text-red-500 hover:bg-red-50 transition-colors"{(icon("log-out","w-4 h-4"))"退出登录"}
                }
            }
        }
    };
    Ok(axum::response::Html(markup.into_string()).into_response())
}
