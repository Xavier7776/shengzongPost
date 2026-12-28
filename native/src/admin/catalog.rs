use super::*;
use axum::extract::{RawQuery, State};
use maud::html;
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
    let op = format!("{}.{}", c.op, action);
    let table = c.table;
    let body = if action != "delete" {
        workspace::body(raw, 4 * 1024 * 1024).await?
    } else {
        Value::Null
    };
    let plan = run(
        "api.begin",
        &json!({"op":op,"admin":true,"body":body,"params":params}),
    )?;
    if plan.get("status").is_some() {
        return workspace::reply(plan);
    }
    let id = params
        .get("id")
        .and_then(|s| s.parse::<i32>().ok())
        .unwrap_or_default();
    let v=if action=="delete"{
 if table=="projects"&&sqlx::query_scalar::<_,bool>("SELECT cover_public_id IS NOT NULL FROM projects WHERE id=$1").bind(id).fetch_optional(db).await?.unwrap_or(false){
 return Err(Failure(StatusCode::CONFLICT,"请先在原站处理托管的封面图片。"))
 }
 sqlx::query_scalar::<_,Value>(&format!("DELETE FROM {table} t WHERE id=$1 RETURNING to_jsonb(t)")).bind(id).fetch_optional(db).await.map_err(db_error)?
 }else{
 let creating=action=="create";
 let draft=&plan["calls"][0][1][if creating{0}else{1}];
 validate(table,draft)?;
 let cols:Vec<_>=c.columns.split_ascii_whitespace().filter(|k|draft.get(*k).is_some()&&(*k!="cover_public_id"||draft[*k].is_null()&&creating)).collect();
 if cols.is_empty(){return Err(bad())}
 let fields=cols.join(",");
 let sql=if creating{format!("INSERT INTO {table} ({fields}) SELECT {fields} FROM jsonb_populate_record(NULL::{table}, $1) RETURNING to_jsonb({table})")}
 else{
 let updates=cols.iter().map(|k|format!("{k}=new.{k}")).collect::<Vec<_>>().join(",");
 let touch=if table=="projects"{",updated_at=now()"}else{""};
 format!("UPDATE {table} AS t SET {updates}{touch} FROM jsonb_populate_record(NULL::{table}, $1) AS new WHERE t.id=$2 RETURNING to_jsonb(t)")
 };
 let mut q=sqlx::query_scalar(&sql).bind(draft);
 if !creating{q=q.bind(id)}
 q.fetch_optional(db).await.map_err(db_error)?
 }.ok_or_else(missing)?;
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
    page(
        &uri,
        c.title,
        html! {
                       header class="admin-bar bg-white border-b border-gray-100 px-8 py-5"{
                       a href="/admin" aria-label="返回后台"{(layout::icon("arrow-left","w-5 h-5"))}
                       h1 class="font-black text-xl flex-1"{(c.title)}
                       @if c.op.starts_with("admin."){a class=(BUTTON) href="/admin/shop"{"鼠标效果"}a class=(BUTTON) href="/admin/shop?tab=frames"{"头像框"}}
                       @if !images&&!gallery{button class=(PRIMARY) data-operation="catalog-edit"{"+ 新增"}}
                       }
                       main class="max-w-4xl mx-auto px-8 py-10" id="catalog" data-api=(c.api){
                       @if c.table=="cursor_effects"{
        details class="mb-6"{summary class=(BUTTON){"导入宠物"}
        div.admin-bar class="my-4"{input id="pet-search" placeholder="搜索宠物" aria-label="搜索宠物";button class=(BUTTON) data-operation="pet-search"{"浏览"}}
        div id="pet-results"{}div class="grid gap-3 mt-3"{
        label{"宠物链接或标识" input id="pet-url" placeholder="https://codex-pets.net/pets/…";}
        label{"价格" input type="number" min="0" id="pet-price" value="300";}
        label{"稀有度" select id="pet-rarity"{@for (v,l) in [("common","普通"),("rare","稀有"),("epic","史诗"),("legendary","传说")]{option value=(v){(l)}}}}
        button class=(BUTTON) data-operation="pet-import"{"确认导入"}
        }}}
        @if images{(media::control("post","上传博文插图"))}
                @if gallery{
                details class="mb-6"{summary class=(BUTTON){"上传图片"}
                div class="grid gap-3 mt-4" id="new-gallery"{
                @for (key,label)in [("title","标题"),("category","分类"),("tags","标签，用逗号分隔"),("description","描述")]{input data-field=(key) placeholder=(label) aria-label=(label);}
                (media::control("gallery","选择图片并上传"))}}
                }
                div class="mb-6"{input id="catalog-search" placeholder="搜索" aria-label="搜索";}p class="text-sm text-gray-500 mb-4"{(list.len())" 条记录"}
                       @for v in &list{
                       @let name=["title","name","filename","url"].iter().map(|k|field(v,k)).find(|s|!s.is_empty()).unwrap_or("未命名");
                       @let picture=["img","url","cover_image","poster_url"].iter().map(|k|layout::media(field(v,k))).find(|s|!s.is_empty()).unwrap_or_default();
                       article.admin-row data-catalog=(v) data-id=(v["id"]){
                       @if !picture.is_empty(){a href=(picture) rel="noopener noreferrer" target="_blank"{img src=(picture) loading="lazy" class="w-24 h-16 object-cover rounded-xl" alt="";}}
                       div class="flex-1 min-w-0"{h2 class="font-bold truncate"{(name)}p class="text-xs text-gray-500 truncate"{@for k in ["subtitle","tagline","description","post_slug","category","key"]{(field(v,k))" "}}}
                       @if images{button class=(BUTTON) data-operation="copy-url"{"复制链接"}}@else{
                       @if let Some(on)=v["enabled"].as_bool(){button class=(BUTTON) data-operation="catalog-toggle"{(if on{"停用"}else{"启用"})}}
                       button class=(BUTTON) data-operation="catalog-edit"{"编辑"}
                       @if !gallery{button class=(BUTTON) data-operation="catalog-remove"{"删除"}}
                       }
                       }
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
 'stats',(SELECT jsonb_build_object('total_visits',count(*),'unique_visitors',count(DISTINCT visitor_id),'today_visits',count(*)FILTER(WHERE day=current_date)) FROM visits),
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
        header class="admin-bar px-8 py-5 bg-white border-b"{a href="/admin"{(layout::icon("arrow-left","w-5 h-5"))}h1 class="text-xl font-black flex-1"{"访客统计"}
        @for(k,t)in[("7d","近 7 天"),("30d","近 30 天"),("90d","近 90 天"),("all","全部")]{a class=(BUTTON) aria-pressed=(k==range) href=(format!("?range={k}")){(t)}}}
        main class="max-w-5xl mx-auto px-6 py-10"{
        div class="grid grid-cols-3 gap-4 mb-6"{@for(k,t)in[("total_visits","总访问量"),("unique_visitors","独立访客"),("today_visits","今日访问")]{div class="rounded-xl p-4 bg-white border"{small{(t)}h2 class="text-2xl font-black"{(v["stats"][k])}}}}
        section class="bg-white rounded-xl border p-6 mb-6"{h2 class="font-bold"{"每日访问趋势"}
        div style="display:flex;align-items:end;gap:4px;height:180px;overflow-x:auto"{
        @for d in trend{div style=(format!("flex:1;min-width:4px;max-width:40px;border-radius:4px 4px 0 0;background:#2563eb;height:{}%",d["visits"].as_u64().unwrap_or(0)*100/max)) title=(format!("{} · {} 次",field(d,"date"),d["visits"])){}}
        @if trend.is_empty(){p{"暂无数据"}}
        }}
        @for(k,name,key)in[("topPages","热门页面","path"),("topReferrers","访问来源","referrer")]{section class="bg-white rounded-xl border p-6 mb-6"{h2 class="font-bold"{(name)}@for row in rows(&v[k]){div class="flex justify-between py-2 text-sm"{span class="truncate"{(field(row,key))}b{(row["visits"])}}}}}
        }
        },
    )
}
