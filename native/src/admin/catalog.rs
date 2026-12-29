use super::*;
use crate::layout::icon;
use axum::extract::{RawQuery, State};
use maud::{Markup, html};
use views::{BUTTON, PRIMARY, page};
struct Catalog {
    table: &'static str,
    op: &'static str,
    title: &'static str,
    api: &'static str,
    columns: &'static str,
    sort: &'static str,
}
const PROJECTS: Catalog = Catalog {
    table: "projects",
    op: "content.projects",
    title: "个人项目",
    api: "/api/projects",
    columns: "slug name tagline description content year tech_stack highlights demo_url github_url cover_image cover_public_id attachments sort_order enabled",
    sort: "sort_order,created_at DESC",
};
const SLIDES: Catalog = Catalog {
    table: "hero_slides",
    op: "content.slides",
    title: "轮播管理",
    api: "/api/slides",
    columns: "img title subtitle sort_order enabled",
    sort: "sort_order,created_at",
};
const GALLERY: Catalog = Catalog {
    table: "gallery_images",
    op: "content.gallery",
    title: "Gallery 管理",
    api: "/api/gallery",
    columns: "title description tags category sort_order is_featured",
    sort: "is_featured DESC,sort_order,created_at DESC",
};
const IMAGES: Catalog = Catalog {
    table: "post_images",
    op: "images.list",
    title: "博文插图",
    api: "/api/posts/image",
    columns: "",
    sort: "created_at DESC",
};
const FRAMES: Catalog = Catalog {
    table: "avatar_frames",
    op: "admin.frames",
    title: "商城管理",
    api: "/api/admin/shop/frames",
    columns: "name key css_key description price rarity enabled",
    sort: "id DESC",
};
const CURSORS: Catalog = Catalog {
    table: "cursor_effects",
    op: "admin.cursors",
    title: "商城管理",
    api: "/api/admin/shop/cursors",
    columns: "name key description price rarity enabled render_type poster_url sprite_url emoji cols rows fps frame_width frame_height scale follow_easing state_map",
    sort: "id DESC",
};
fn catalog(uri: &Uri) -> Result<&'static Catalog> {
    let path = uri.path();
    for c in [&PROJECTS, &SLIDES, &GALLERY, &IMAGES, &FRAMES, &CURSORS] {
        if path == c.api || path.strip_prefix(c.api).is_some_and(|s| s.starts_with('/')) {
            return Ok(c);
        }
    }
    Ok(match path {
        "/admin/projects" => &PROJECTS,
        "/admin/slides" => &SLIDES,
        "/admin/gallery" => &GALLERY,
        "/admin/post-images" => &IMAGES,
        "/admin/shop" if uri.query() == Some("tab=frames") => &FRAMES,
        "/admin/shop" => &CURSORS,
        _ => return Err(missing()),
    })
}
async fn entries(db: &PgPool, c: &Catalog, slug: Option<&str>) -> Result<Vec<Value>> {
    if c.table == "post_images" {
        return Ok(sqlx::query_scalar("SELECT to_jsonb(i) FROM post_images i WHERE $1::text IS NULL OR post_slug=$1 ORDER BY created_at DESC").bind(slug).fetch_all(db).await?);
    }
    Ok(sqlx::query_scalar(&format!(
        "SELECT to_jsonb(t) FROM {} t ORDER BY {}",
        c.table, c.sort
    ))
    .fetch_all(db)
    .await?)
}
pub(super) async fn read(
    auth: Option<Extension<Auth>>,
    State(pool): State<PgPool>,
    uri: Uri,
    RawQuery(raw): RawQuery,
    h: HeaderMap,
) -> Result<Response> {
    let c = catalog(&uri)?;
    let p = routes::params(raw);
    if p["admin"] != "1" && matches!(c.table, "projects" | "hero_slides") {
        return Ok(Json(
            data::list(
                &pool,
                if c.table == "projects" {
                    "getEnabledProjects"
                } else {
                    "getEnabledHeroSlides"
                },
            )
            .await?,
        )
        .into_response());
    }
    let Extension(auth) = auth.ok_or_else(session::denied)?;
    let db = &gate(&auth, &h, false).await?.db;
    let v = entries(db, c, p["slug"].as_str()).await?;
    Ok(Json(match c.table {
        "avatar_frames" => json!({"frames":v}),
        "cursor_effects" => json!({"effects":v}),
        _ => Value::Array(v),
    })
    .into_response())
}
fn validate(table: &str, v: &Value) -> Result<()> {
    for k in [
        "img",
        "cover_image",
        "demo_url",
        "github_url",
        "poster_url",
        "sprite_url",
    ] {
        if let Some(s) = v[k].as_str()
            && !s.is_empty()
            && !(s.starts_with('/') && !s.starts_with("//") && !s.contains('\\')
                || url::Url::parse(s)
                    .is_ok_and(|u| matches!(u.scheme(), "https" | "http") && u.has_host()))
        {
            return Err(bad());
        }
    }
    if matches!(table, "avatar_frames" | "cursor_effects")
        && v.get("price")
            .is_some_and(|p| p.as_u64().is_none_or(|v| v > i32::MAX as u64))
    {
        return Err(bad());
    }
    for k in [
        "sort_order",
        "cols",
        "rows",
        "scale",
        "fps",
        "frame_width",
        "frame_height",
    ] {
        if let Some(n) = v.get(k)
            && n.as_i64().is_none_or(|n| {
                if k == "sort_order" {
                    n.unsigned_abs() > i32::MAX as u64
                } else {
                    !(1..=8192).contains(&n)
                }
            })
        {
            return Err(bad());
        }
    }
    Ok(())
}
// Identifiers come only from the static catalog above. Postgres converts the bound
// JSON to the table's native column types and defaults apply to omitted columns.
pub(super) async fn write(
    Extension(auth): Extension<Auth>,
    uri: Uri,
    h: HeaderMap,
    method: Method,
    Param(params): Param<std::collections::HashMap<String, String>>,
    raw: Body,
) -> Result<Response> {
    let db = &gate(&auth, &h, true).await?.db;
    let c = catalog(&uri)?;
    let action = match method {
        Method::POST => "create",
        Method::PATCH => "update",
        Method::DELETE => "delete",
        _ => return Err(bad()),
    };
    let images = c.table == "post_images";
    let op = if images {
        "images.delete".to_owned()
    } else {
        format!("{}.{}", c.op, action)
    };
    let query = routes::params(uri.query().map(str::to_owned));
    let table = c.table;
    let body = if action != "delete" {
        workspace::body(raw, 4 * 1024 * 1024).await?
    } else {
        Value::Null
    };
    let plan = run(
        "api.begin",
        &json!({"op":op,"admin":true,"body":body,"params":params,"query":query}),
    )?;
    if plan.get("status").is_some() {
        return workspace::reply(plan);
    }
    let id = if images {
        field(&query, "id").parse::<i32>().map_err(|_| bad())?
    } else {
        params
            .get("id")
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or_default()
    };
    let v = if action == "delete" {
        // Keep the gallery record available for retry if its required cleanup fails.
        let mut tx = db.begin().await?;
        let sql = format!("DELETE FROM {table} t WHERE id=$1 RETURNING to_jsonb(t)");
        let row = sqlx::query_scalar::<_, Value>(&sql)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_error)?
            .ok_or_else(missing)?;
        if let Some(level) = plan["asset"].as_str() {
            let key = if table == "projects" {
                "cover_public_id"
            } else {
                "public_id"
            };
            if let Err(e) = media::remove(field(&row, key)).await {
                if level == "required" {
                    return Err(e);
                }
                eprintln!("optional media cleanup failed ({})", e.0);
            }
        }
        tx.commit().await?;
        row
    } else {
        let creating = action == "create";
        let mut draft = plan["calls"][0][1][if creating { 0 } else { 1 }].clone();
        validate(table, &draft)?;
        if table == "projects" {
            // Derive the managed ID from the pinned URL instead of accepting an arbitrary deletion target.
            draft
                .as_object_mut()
                .ok_or_else(bad)?
                .remove("cover_public_id");
            if draft.get("cover_image").is_some() {
                draft["cover_public_id"] = json!(media::project_id(field(&draft, "cover_image")));
            }
        }
        let cols: Vec<_> = c
            .columns
            .split_ascii_whitespace()
            .filter(|k| draft.get(*k).is_some())
            .collect();
        if cols.is_empty() {
            return Err(bad());
        }
        let fields = cols.join(",");
        let sql = if creating {
            format!(
                "INSERT INTO {table} ({fields}) SELECT {fields} FROM jsonb_populate_record(NULL::{table}, $1) RETURNING to_jsonb({table})"
            )
        } else {
            let updates = cols
                .iter()
                .map(|k| format!("{k}=new.{k}"))
                .collect::<Vec<_>>()
                .join(",");
            let touch = if table == "projects" {
                ",updated_at=now()"
            } else {
                ""
            };
            format!(
                "UPDATE {table} AS t SET {updates}{touch} FROM jsonb_populate_record(NULL::{table}, $1) AS new WHERE t.id=$2 RETURNING to_jsonb(t)"
            )
        };
        let mut q = sqlx::query_scalar(&sql).bind(&draft);
        if !creating {
            q = q.bind(id)
        }
        q.fetch_optional(db)
            .await
            .map_err(db_error)?
            .ok_or_else(missing)?
    };
    workspace::reply(run("api.finish", &json!({"op":op,"values":[v]}))?)
}
fn label(k: &str) -> &str {
    match k {
        "sort_order" => "排序",
        "enabled" => "启用",
        "title" => "标题",
        "subtitle" => "描述",
        "img" => "图片 URL",
        "name" => "名称",
        "year" => "年份",
        "description" => "简介",
        "tagline" => "一句话介绍",
        "content" => "正文",
        "tags" => "标签",
        "category" => "分类",
        "tech_stack" => "技术栈",
        "highlights" => "亮点",
        "demo_url" => "演示链接",
        "github_url" => "GitHub",
        "cover_image" => "封面",
        "is_featured" => "精选",
        "price" => "积分",
        "rarity" => "稀有度",
        "render_type" => "渲染类型",
        "key" => "标识",
        "css_key" => "CSS 标识",
        _ => k,
    }
}
pub(super) async fn manage(
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    uri: Uri,
) -> Result<Response> {
    let Some(db) = page_db(&auth, &h).await? else {
        return Ok(login());
    };
    let c = catalog(&uri)?;
    let list = entries(&db, c, None).await?;
    let images = c.table == "post_images";
    let gallery = c.table == "gallery_images";
    let projects = c.table == "projects";
    let slides = c.table == "hero_slides";
    let shop = matches!(c.table, "avatar_frames" | "cursor_effects");
    let view = match uri.query() {
        Some("tab=online") => "online",
        Some("tab=existing") => "existing",
        Some("tab=cursors") => "cursors",
        Some("tab=frames") => "frames",
        _ => "import",
    };
    page(
        &uri,
        c.title,
        html! {
                      @if projects{header class="bg-white border-b border-gray-100 px-8 py-5 flex items-center justify-between"{
                          div class="flex items-center gap-4"{a href="/admin" class="flex items-center gap-2 text-gray-500 hover:text-gray-900 text-sm font-bold transition-colors"{(icon("arrow-left","w-4 h-4"))"返回"}
                          div{h1 class="text-xl font-black tracking-tighter text-gray-900"{"个人项目" span class="text-blue-600"{"."}}p class="text-xs text-gray-400 mt-0.5"{(list.len())" 个项目"}}}
                          button class="flex items-center gap-2 bg-blue-600 hover:bg-blue-700 text-white text-sm font-bold px-4 py-2 rounded-lg transition-colors" data-operation="catalog-edit"{(icon("plus","w-4 h-4"))"新建项目"}}}
                      @else if slides{
                          (views::admin_header("首页轮播管理",&format!("{} 张幻灯片 · {} 张已启用",list.len(),list.iter().filter(|v|v["enabled"]==true).count()),html!{
                          a href="/" target="_blank" rel="noopener" class="text-xs font-bold text-gray-400 hover:text-blue-600 transition-colors flex items-center gap-1.5 border border-gray-200 hover:border-blue-300 px-3 py-1.5 rounded-xl"{(icon("eye","w-3.5 h-3.5"))"预览首页"}}))
                      }@else if images{(images_header(&list))}@else if gallery{(views::admin_header("Gallery 管理",&format!("{} 张图片",list.len()),html!{}))}
        @else if shop{header class="bg-white border-b border-gray-100 px-8 py-5"{div class="flex items-center gap-4"{a href="/admin" class="text-gray-400 hover:text-gray-700 transition-colors"{(icon("arrow-left","w-5 h-5"))}
        div{h1 class="text-xl font-black tracking-tighter text-gray-900"{"ARC" span class="text-blue-600"{"."}" 商城管理"}p class="text-xs text-gray-400 mt-0.5 flex items-center gap-3"{a href="?tab=cursors" class="flex items-center gap-1"{(icon("mouse-pointer-2","w-3 h-3"))"鼠标效果"}a href="?tab=frames" class="flex items-center gap-1"{(icon("square","w-3 h-3"))"头像框"}}}}}}
        main class=(if images{"max-w-7xl mx-auto px-8 py-8"}else if gallery{"max-w-6xl mx-auto px-8 py-10 space-y-8"}else if shop{"max-w-6xl mx-auto px-8 py-8"}else{"max-w-4xl mx-auto px-8 py-10 space-y-4"}) id="catalog" data-api=(c.api){
        @if shop{div class="space-y-6"{(shop_tabs(view))}}
        @if images{(image_filters(&list))}
        @if gallery{(photo_catalog(&list))}
        @if !gallery&&(!shop||!matches!(view,"import"|"online")){
        @if shop{div class="my-6"{input id="catalog-search" placeholder="搜索" aria-label="搜索";}p class="text-sm text-gray-500 mb-4"{(list.len())" 条记录"}}
        @if slides&&list.is_empty(){div class="text-center py-12 text-gray-300"{(icon("layers","w-10 h-10 mx-auto mb-3"))p class="font-bold text-sm"{"暂无幻灯片，点击下方创建第一张"}}div class="space-y-3"{}}
               @for v in &list{
               @if projects{(project_card(v))}@else{
                                     @let name=["title","name","filename","url"].iter().map(|k|field(v,k)).find(|s|!s.is_empty()).unwrap_or("未命名");
                                     @let picture=["img","url","cover_image","poster_url"].iter().map(|k|layout::media(field(v,k))).find(|s|!s.is_empty()).unwrap_or_default();
                                     article.admin-row data-image-slug=(field(v,"post_slug")) data-catalog=(v) data-id=(v["id"]){
                                     @if !picture.is_empty(){a href=(picture) rel="noopener noreferrer" target="_blank"{img src=(picture) loading="lazy" class="w-24 h-16 object-cover rounded-xl" alt="";}}
                                     div class="flex-1 min-w-0"{h2 class="font-bold truncate"{(name)}p class="text-xs text-gray-500 truncate"{@for k in ["subtitle","tagline","description","post_slug","category","key"]{(field(v,k))" "}}}
                                     @if images{button class=(BUTTON) data-operation="copy-url"{"复制链接"}}@else{
                                     @if let Some(on)=v["enabled"].as_bool(){button class=(BUTTON) data-operation="catalog-toggle"{(if on{"停用"}else{"启用"})}}
                                     button class=(BUTTON) data-operation="catalog-edit"{"编辑"}
                                     }
                                     button class=(BUTTON) data-operation="catalog-remove"{"删除"}
                                     }
                                     }
                      }
                      @if slides{div{button data-operation="catalog-edit" class="w-full flex items-center justify-center gap-2 border-2 border-dashed border-gray-200 hover:border-blue-400 hover:bg-blue-50 text-gray-400 hover:text-blue-600 rounded-2xl py-6 text-sm font-bold transition-all duration-200"{(icon("plus","w-4 h-4"))"新建幻灯片"}}}
                      }
        dialog id="catalog-modal" class="rounded-2xl p-6 m-auto w-full max-w-lg" style="max-height:90dvh"{
                                     h2 class="text-lg font-bold mb-4"{(c.title)}
                                     @for k in c.columns.split_ascii_whitespace().filter(|k|!matches!(*k,"cover_public_id"|"attachments")){
                                     @let kind=match k{"enabled"|"is_featured"=>"checkbox","sort_order"|"price"|"fps"|"cols"|"rows"|"scale"|"frame_width"|"frame_height"|"follow_easing"=>"number",_=>"text"};
                                     label class="block mb-3"{(label(k))" "
                                     @if matches!(k,"content"|"description"|"highlights"){textarea data-column=(k) rows="3"{}}
                                     @else{input type=(kind) data-column=(k);}
                                     }
                                     }
                                     @match c.table{"projects"=>{(media::control("project","上传封面"))},"hero_slides"=>{(media::control("slide","上传轮播图"))},"cursor_effects"=>{(media::control("cursor","上传 GIF"))},_=>{}}
                                     p id="catalog-error" class="text-red-600" role="alert"{}
                                     div.admin-bar{button class=(BUTTON) data-operation="catalog-cancel"{"取消"}button class=(PRIMARY) data-operation="catalog-save"{"保存"}}
                                     }
                                     }
                                     },
    )
}
pub(super) async fn analytics(
    Extension(auth): Extension<Auth>,
    uri: Uri,
    h: HeaderMap,
    RawQuery(raw): RawQuery,
) -> Result<Response> {
    let api = uri.path().starts_with("/api/");
    let Some(db) = page_db(&auth, &h).await? else {
        return if api {
            Err(session::denied())
        } else {
            Ok(login())
        };
    };
    let q = routes::params(raw);
    let range = match field(&q, "range") {
        "30d" => "30d",
        "90d" => "90d",
        "all" => "all",
        _ => "7d",
    };
    let days = range.trim_end_matches('d').parse::<i32>().ok();
    let v:Value=sqlx::query_scalar("WITH visits AS (SELECT visitor_id,created_at::date AS day,path,coalesce(nullif(referrer,''),'(直接访问)') AS source FROM visitor_tracking WHERE $1::int IS NULL OR created_at>=now()-make_interval(days=>$1))
 SELECT jsonb_build_object('range',$2::text,
 'stats',(SELECT jsonb_build_object('total_visits',count(*),'page_views',count(*),'unique_visitors',count(DISTINCT visitor_id),'today_visits',count(*)FILTER(WHERE day=current_date),'avg_pages_per_visitor',coalesce(round(count(*)::numeric/nullif(count(distinct visitor_id),0),2),0)) FROM visits),
 'dailyTrend',ARRAY(SELECT to_jsonb(d) FROM (SELECT day AS date,count(*) AS visits,count(DISTINCT visitor_id) AS unique_visitors FROM visits GROUP BY day ORDER BY day) d),
 'topPages',ARRAY(SELECT to_jsonb(p) FROM (SELECT path,count(*) AS visits FROM visits GROUP BY path ORDER BY visits DESC LIMIT 10) p),
 'topReferrers',ARRAY(SELECT to_jsonb(r) FROM (SELECT source AS referrer,count(*) AS visits FROM visits GROUP BY source ORDER BY visits DESC LIMIT 10) r))")
 .bind(days).bind(range).fetch_one(&db).await?;
    if api {
        return Ok(Json(v).into_response());
    }
    let trend = rows(&v["dailyTrend"]);
    let max = trend
        .iter()
        .filter_map(|d| d["visits"].as_u64())
        .max()
        .unwrap_or(1);
    page(
        &uri,
        "数据分析",
        html! {

        (views::admin_header("数据分析","访客监控仪表盘",html!{
        div class="flex items-center gap-2"{@for(k,t)in[("7d","近 7 天"),("30d","近 30 天"),("90d","近 90 天"),("all","全部")]{
        @if k==range{button type="button" disabled aria-current="true" class="text-xs font-bold px-3.5 py-2 rounded-xl transition-colors disabled:opacity-50 bg-blue-600 text-white"{(t)}}@else{a class="text-xs font-bold px-3.5 py-2 rounded-xl transition-colors disabled:opacity-50 bg-gray-100 hover:bg-gray-200 text-gray-700" href=(format!("?range={k}")){(t)}}}
        a class="p-2 rounded-xl bg-gray-100 hover:bg-gray-200 text-gray-500 transition-colors disabled:opacity-50" title="刷新" href=(format!("?range={range}")){(icon("refresh-cw","w-4 h-4"))}}
        }))
        main class="max-w-6xl mx-auto px-8 py-8 space-y-6"{
        div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4"{
        @for (k,t,sym,bg,note) in [("total_visits","总访问量","eye","w-8 h-8 rounded-xl flex items-center justify-center text-blue-600 bg-blue-50","页面浏览量 "),("today_visits","今日访问","activity","w-8 h-8 rounded-xl flex items-center justify-center text-amber-600 bg-amber-50","今日 0 点至今"),("unique_visitors","独立访客","users","w-8 h-8 rounded-xl flex items-center justify-center text-green-600 bg-green-50","按 visitor_id 去重"),("avg_pages_per_visitor","平均浏览页数","trending-up","w-8 h-8 rounded-xl flex items-center justify-center text-purple-600 bg-purple-50","总访问 / 独立访客")]{
        div class="bg-white border border-gray-100 rounded-2xl p-5 hover:shadow-md transition-shadow"{div class="flex items-center justify-between"{span class="text-[10px] font-black uppercase tracking-widest text-gray-400"{(t)}div class=(bg){(icon(sym,"w-4 h-4"))}}
        p class="mt-3 text-2xl font-black tracking-tight text-gray-900"{(v["stats"][k])}p class="mt-1 text-xs text-gray-400"{(note)@if k=="total_visits"{(v["stats"]["page_views"])}}}}}
        div class="bg-white border border-gray-100 rounded-2xl p-6"{div class="flex items-center justify-between mb-4"{h2 class="text-sm font-black text-gray-900 flex items-center gap-2"{(icon("chart-column","w-4 h-4 text-blue-600"))"每日访问趋势"}span class="text-[10px] text-gray-400 font-bold uppercase tracking-widest"{(trend.len())" 天数据"}}
        @if trend.is_empty(){div class="h-[300px] flex items-center justify-center text-gray-300 text-sm"{"暂无数据"}}@else{
        div style="display:flex;align-items:end;gap:4px;height:300px;overflow-x:auto"{
        @for d in trend{
        @let hint=format!("{} · {} 次 · {} 位访客",field(d,"date"),d["visits"],d["unique_visitors"]);
        div style="height:100%;display:flex;align-items:end;flex:1;min-width:8px;max-width:48px" title=(&hint) aria-label=(&hint) tabindex="0"{
        @for (key,color) in [("visits","#2563eb"),("unique_visitors","#047857")]{
        div style=(format!("flex:1;border-radius:3px 3px 0 0;background:{color};height:{}%",d[key].as_u64().unwrap_or(0)*100/max)){}
        }}}}}}
        div class="grid grid-cols-1 lg:grid-cols-2 gap-6"{
        @for(k,name,key)in[("topPages","热门页面 Top 10","path"),("topReferrers","来源分析 Top 10","referrer")]{
        div class="bg-white border border-gray-100 rounded-2xl p-6"{h2 class="text-sm font-black text-gray-900 mb-4 flex items-center gap-2"{(icon("chart-column",if key=="path"{"w-4 h-4 text-blue-600"}else{"w-4 h-4 text-blue-600"}))(name)}
        @if rows(&v[k]).is_empty(){div class="h-[300px] flex items-center justify-center text-gray-300 text-sm"{"暂无数据"}}
        @else{
        @let peak=v[k][0]["visits"].as_u64().unwrap_or(1).max(1);
        @for row in rows(&v[k]){div class="flex justify-between py-1 text-sm"{span class="truncate"{(field(row,key))}b{(row["visits"])}}
        div class="h-1.5 bg-blue-500 rounded-full" style=(format!("width:{}%",row["visits"].as_u64().unwrap_or_default()*100/peak)){}
        }}}}}
        div class="bg-white border border-gray-100 rounded-2xl p-6"{h2 class="text-sm font-black text-gray-900 mb-4 flex items-center gap-2"{(icon("chart-column","w-4 h-4 text-blue-600"))"热门页面明细"}
        @if rows(&v["topPages"]).is_empty(){div class="h-[100px] flex items-center justify-center text-gray-300 text-sm"{"暂无数据"}}
        @for row in rows(&v["topPages"]){div class="flex justify-between py-2 text-sm"{span class="truncate"{(field(row,"path"))}b{(row["visits"])}}}}
        }
                      },
    )
}

fn project_card(v: &Value) -> Markup {
    let cover = layout::media(field(v, "cover_image"));
    let on = v["enabled"] == true;
    html! {
    article class="bg-white rounded-2xl border border-gray-100 p-5 hover:shadow-md transition-shadow" data-catalog=(v) data-id=(v["id"]){
    div class="flex items-start gap-4"{
    div class="relative w-24 h-24 rounded-xl overflow-hidden bg-gray-100 flex-shrink-0"{
    @if cover.is_empty(){div class="w-full h-full flex items-center justify-center text-gray-300 text-xs"{"无封面"}}
    @else{img class="object-cover w-full h-full" src=(cover) alt=(field(v,"name"));}}
    div class="flex-1 min-w-0"{div class="flex items-center gap-2 flex-wrap mb-1"{h3 class="text-base font-black text-gray-900 truncate"{(field(v,"name"))}
    @if !on{span class="text-[10px] font-bold text-gray-400 bg-gray-100 px-2 py-0.5 rounded"{"已隐藏"}}}
    @if !field(v,"tagline").is_empty(){p class="text-sm text-gray-500 mb-2 truncate"{(field(v,"tagline"))}}
    @if !rows(&v["tech_stack"]).is_empty(){div class="flex flex-wrap gap-1"{@for t in rows(&v["tech_stack"]){span class="text-[10px] font-bold bg-gray-50 text-gray-500 px-1.5 py-0.5 rounded border border-gray-100"{(t.as_str().unwrap_or_default())}}}}}
    div class="flex items-center gap-1 flex-shrink-0"{
    button data-operation="catalog-edit" title="编辑" class="w-8 h-8 flex items-center justify-center rounded-lg hover:bg-gray-100 text-gray-500 hover:text-blue-600 transition-colors"{(icon("pen-line","w-4 h-4"))}
    button data-operation="catalog-toggle" title=(if on{"隐藏"}else{"启用"}) class=(format!("w-8 h-8 flex items-center justify-center rounded-lg transition-colors disabled:opacity-50 {}",if on{"hover:bg-amber-50 text-gray-500 hover:text-amber-600"}else{"hover:bg-emerald-50 text-gray-400 hover:text-emerald-600"})){span class="text-xs font-black"{(if on{"ON"}else{"OFF"})}}
    button data-operation="catalog-remove" title="删除" class="w-8 h-8 flex items-center justify-center rounded-lg hover:bg-red-50 text-gray-500 hover:text-red-600 transition-colors disabled:opacity-50"{(icon("trash-2","w-4 h-4"))}}}}}
}

fn images_header(list: &[Value]) -> Markup {
    let bytes = list.iter().filter_map(|i| i["size"].as_u64()).sum::<u64>();
    let size = if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1048576 {
        format!("{:.1} KB", bytes as f64 / 1024.)
    } else {
        format!("{:.1} MB", bytes as f64 / 1048576.)
    };
    html! {
    header class="bg-white border-b border-gray-100 px-8 py-5 flex items-center justify-between gap-4"{
    div class="flex items-center gap-4"{
    a href="/admin" class="flex items-center gap-1.5 text-xs font-black tracking-widest text-gray-400 hover:text-gray-900 transition-colors"{(icon("arrow-left","w-3.5 h-3.5"))"后台"}
    div class="w-px h-4 bg-gray-200"{}div{h1 class="text-base font-black tracking-tighter text-gray-900"{"博文插图管理"}
    p class="text-[11px] text-gray-400 mt-0.5"{(list.len())" 张图片 · "(size)}}}
    div data-media="" class="flex items-center gap-2"{
    a href="/admin/post-images" class="flex items-center gap-1.5 text-xs font-bold text-gray-500 hover:text-gray-900 px-3 py-2 rounded-xl hover:bg-gray-100 transition-colors disabled:opacity-40"{(icon("refresh-cw","w-3.5 h-3.5"))"刷新"}
    label for="image-upload" class="catalog-upload cursor-pointer flex items-center gap-2 bg-blue-600 hover:bg-blue-700 text-white text-xs font-bold px-4 py-2.5 rounded-xl transition-colors disabled:opacity-60"{(icon("image-plus","w-3.5 h-3.5"))"上传图片"}
    input type="file" id="image-upload" hidden accept="image/jpeg,image/png,image/webp,image/gif" data-asset="post";
    small role="status" class="text-sm text-gray-500"{}}
    }}
}
fn image_filters(list: &[Value]) -> Markup {
    let slugs = list
        .iter()
        .map(|v| field(v, "post_slug"))
        .filter(|s| !s.is_empty())
        .collect::<std::collections::BTreeSet<_>>();
    html! {
    div class="flex items-center gap-3 mb-6"{
    div class="relative flex-1 max-w-xs"{(icon("search","absolute left-3 top-1/2 -translate-y-1/2 w-3.5 h-3.5 text-gray-400 pointer-events-none"))
    input id="catalog-search" class="image-filter w-full pl-9 pr-8 py-2 text-sm bg-white border border-gray-200 rounded-xl focus:outline-none focus:border-blue-400 transition-colors" placeholder="搜索文件名或 slug…";}
    div class="relative"{(icon("funnel","absolute left-3 top-1/2 -translate-y-1/2 w-3.5 h-3.5 text-gray-400 pointer-events-none"))
    select id="image-filter" aria-label="关联文章" class="image-filter pl-9 pr-8 py-2 text-sm bg-white border border-gray-200 rounded-xl focus:outline-none focus:border-blue-400 appearance-none cursor-pointer min-w-[160px]"{
    option value=""{"全部文章"}option value="__none"{"未关联文章"}@for slug in slugs{option value=(slug){(slug)}}}}
    span class="ml-auto text-xs text-gray-400"{span id="image-count"{(list.len())}" / "(list.len())" 张"}}
    @if list.is_empty(){div class="flex flex-col items-center py-24 gap-3 text-gray-300"{
    (icon("image-off","w-12 h-12"))p class="text-sm"{"还没有上传任何博文插图"}
    label class="first-upload cursor-pointer mt-2 text-xs text-blue-500 hover:text-blue-700 font-bold" for="image-upload"{"立即上传第一张"}}}}
}

fn shop_tabs(view: &str) -> Markup {
    let import = matches!(view, "import" | "online" | "existing");
    html! {
    div class="flex gap-1 p-1 bg-gray-100 rounded-2xl max-w-lg"{
    @for (url,label,sym,active) in [("/admin/shop","宠物导入","download",import),("?tab=cursors","鼠标效果","mouse-pointer-2",view=="cursors"),("?tab=frames","头像框","square",view=="frames")]{
    a href=(url) class=(if active{"flex-1 flex items-center justify-center gap-1.5 text-sm font-bold py-2.5 rounded-xl transition-all bg-white text-gray-900 shadow-sm"}else{"flex-1 flex items-center justify-center gap-1.5 text-sm font-bold py-2.5 rounded-xl transition-all text-gray-400 hover:text-gray-600"}){(icon(sym,"w-3.5 h-3.5"))(label)}}}
    @if import{div class="space-y-6"{
    div class="flex gap-1 p-1 bg-gray-100 rounded-2xl max-w-xl"{@for (url,label,sym,key) in [("/admin/shop","URL 导入","link-2","import"),("?tab=online","在线浏览","grid-3x3","online"),("?tab=existing","现有效果","list","existing")]{
    a href=(url) class=(if view==key{"flex-1 flex items-center justify-center gap-1.5 text-sm font-bold py-2.5 rounded-xl transition-all bg-white text-gray-900 shadow-sm"}else{"flex-1 flex items-center justify-center gap-1.5 text-sm font-bold py-2.5 rounded-xl transition-all text-gray-400 hover:text-gray-600"}){(icon(sym,"w-3.5 h-3.5"))(label)}}}
    @if view!="existing"{
    @if view=="online"{div class="flex gap-3"{input id="pet-search" placeholder="搜索宠物" aria-label="搜索宠物";button class=(BUTTON) data-operation="pet-search"{"浏览"}}div id="pet-results"{}}
    div class="space-y-5"{div class="bg-white border border-gray-100 rounded-2xl p-6 shadow-sm"{
    div class="flex items-start gap-3 mb-4"{div class="w-9 h-9 rounded-xl bg-blue-50 flex items-center justify-center"{(icon("download","w-4 h-4 text-blue-600"))}
    div class="flex-1 min-w-0"{h3 class="font-black text-gray-900"{"一键导入"}p class="text-xs text-gray-500 mt-0.5"{"粘贴 codex-pets.net 链接或直接输入宠物 key，自动下载 sprite 与 poster 并写入数据库"}}}
    form id="pet-import" class="space-y-4"{
    div{label for="pet-url" class="text-xs font-bold text-gray-600 mb-1.5 block"{"URL / Key"}
    input id="pet-url" required placeholder="例：https://codex-pets.net/pets/cthulhu 或直接 cthulhu" class="w-full px-4 py-3 text-sm bg-gray-50 border border-gray-200 rounded-xl text-gray-900 placeholder-gray-400 focus:outline-none focus:border-blue-400 transition-colors font-mono";
    div class="text-[11px] text-gray-400 mt-1.5 flex items-center gap-1"{(icon("sparkles","w-3 h-3"))"支持格式：完整 URL · /pets/key · 纯 key 文本"}}
    div class="flex gap-4 items-end flex-wrap"{
    div{label for="pet-price" class="text-xs font-bold text-gray-600 mb-1.5 block"{"价格"}input type="number" min="0" value="300" id="pet-price" class="w-28 px-4 py-3 text-sm bg-gray-50 border border-gray-200 rounded-xl text-gray-900 focus:outline-none focus:border-blue-400 transition-colors font-mono";}
    div{label for="pet-rarity" class="text-xs font-bold text-gray-600 mb-1.5 block"{"稀有度"}select id="pet-rarity" class="px-4 py-3 text-sm bg-gray-50 border border-gray-200 rounded-xl text-gray-900 focus:outline-none focus:border-blue-400 transition-colors"{
    @for (v,l) in [("common","Common"),("rare","Rare"),("epic","Epic"),("legendary","Legendary")]{option value=(v){(l)}}}}
    button type="submit" data-operation="pet-import" disabled class="flex-1 min-w-[160px] flex items-center justify-center gap-2 py-3 px-5 bg-gradient-to-br from-blue-600 to-blue-500 hover:from-blue-500 hover:to-blue-400 text-white font-bold rounded-xl disabled:opacity-40 disabled:cursor-not-allowed transition-all shadow-md shadow-blue-500/20"{(icon("download","w-4 h-4"))"导入"}
    }
    }}}}
    }}
    @if !matches!(view,"online"|"import"){button class=(PRIMARY) data-operation="catalog-edit"{"+ 新增"}}
    }
}
fn photo_catalog(list: &[Value]) -> Markup {
    html! {
    label id="gallery-drop" for="gallery-files" class="border-2 border-dashed rounded-2xl p-10 flex flex-col items-center justify-center gap-3 cursor-pointer transition-all duration-200 select-none border-gray-200 hover:border-gray-300 hover:bg-gray-50"{
    input hidden type="file" id="gallery-files" accept="image/jpeg,image/png,image/webp" multiple;
    (icon("upload","w-8 h-8 text-gray-300"))p class="text-sm font-bold text-gray-400"{"点击或拖拽图片，上传前可设置标题和分类"}p class="text-xs text-gray-300"{"支持 JPG、PNG、WEBP，可多选（逐张确认）"}}
    dialog id="new-gallery" class="rounded-2xl p-6 m-auto w-full max-w-lg space-y-4"{
    h2 class="font-bold text-lg"{"上传图片"}
    p id="gallery-file-name" class="text-sm text-gray-400"{}
    @for (key,label)in [("title","标题"),("category","分类"),("tags","标签，用逗号分隔"),("description","描述")]{input data-field=(key) placeholder=(label) aria-label=(label);}
    p id="upload-result" role="status" class="text-sm text-red-500"{}
    div class="flex gap-2"{button id="skip-photo" class=(BUTTON){"跳过"}button id="add-photo" class=(PRIMARY){"确认上传"}}}
    div class="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 gap-4"{@for v in list{
    @let url=layout::media(field(v,"url"));
    article data-catalog=(v) data-id=(v["id"]) class="group bg-white border border-gray-100 rounded-2xl overflow-hidden hover:border-gray-200 hover:shadow-md transition-all duration-200"{
    div class="relative aspect-[4/3] bg-gray-50 overflow-hidden"{img src=(url) alt=(field(v,"title")) loading="lazy" class="w-full h-full object-cover";button class="absolute top-2 right-2 opacity-0 group-hover:opacity-100 bg-red-500 hover:bg-red-600 text-white p-1.5 rounded-xl transition-all duration-200 disabled:opacity-50" data-operation="catalog-remove" title="删除"{(icon("trash-2","w-3.5 h-3.5"))}}
    div class="px-4 py-3"{div class="flex items-start justify-between gap-2"{
    div class="min-w-0"{p class="text-sm font-bold text-gray-900 truncate"{(field(v,"title"))}div class="mt-1 flex items-center gap-1.5 flex-wrap"{
    @if !field(v,"category").is_empty(){span class="inline-block text-[10px] font-black uppercase tracking-widest text-blue-500 bg-blue-50 px-2 py-0.5 rounded-md"{(field(v,"category"))}}
    span class="inline-flex items-center gap-0.5 text-[10px] font-bold text-red-400 px-1 py-0.5"{(icon("heart","w-2.5 h-2.5 fill-current"))(v["likes"].as_u64().unwrap_or_default())}
    @if let (Some(w),Some(h))=(v["width"].as_u64(),v["height"].as_u64()){span class="font-mono text-[9px] text-gray-300"{(w)"×"(h)}}
    }}
    button class="shrink-0 text-gray-300 hover:text-gray-600 p-1 rounded-lg transition-colors" data-operation="catalog-edit" title="编辑"{(icon("pencil","w-3.5 h-3.5"))}
    }}}}}
    }
}
