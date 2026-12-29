use super::*;
use axum::extract::Query;
use std::collections::HashMap;
use url::Url;
const HOST: &str = "https://codex-pets.net";
fn allowed(u: &Url) -> bool {
    let Some(file) = u.path().strip_prefix("/assets/pets/") else {
        return false;
    };
    let Some((stem, ext)) = file.rsplit_once('.') else {
        return false;
    };
    u.scheme() == "https"
        && u.host_str() == Some("codex-pets.net")
        && u.username().is_empty()
        && u.password().is_none()
        && u.port().is_none()
        && u.fragment().is_none()
        && !stem.is_empty()
        && stem
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/_-".contains(&b))
        && matches!(ext, "webp" | "png" | "gif")
}
#[cfg(not(test))]
async fn fetch(url: Url, limit: usize) -> Result<Vec<u8>> {
    let mut r = Client::builder()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|_| failed())?
        .get(url)
        .send()
        .await
        .map_err(|_| failed())?;
    if !r.status().is_success() {
        return Err(failed());
    }
    let mut bytes = vec![];
    while let Some(chunk) = r.chunk().await.map_err(|_| failed())? {
        if bytes.len() + chunk.len() > limit {
            return Err(failed());
        }
        bytes.extend_from_slice(&chunk)
    }
    Ok(bytes)
}
#[cfg(test)]
async fn fetch(url: Url, _: usize) -> Result<Vec<u8>> {
    if allowed(&url) {
        let mut img = Cursor::new(vec![]);
        DynamicImage::new_rgba8(16, 18)
            .write_to(&mut img, ImageFormat::Png)
            .unwrap();
        return Ok(img.into_inner());
    }
    let p = json!({"id":"fixture-pet","displayName":"测试","spritesheetUrl":format!("{HOST}/assets/pets/test.png"),"posterUrl":format!("{HOST}/assets/pets/test.png"),"validationReport":{"cellSize":"2x2"}});
    Ok(json!({"pets":[p],"pet":p}).to_string().into_bytes())
}
async fn metadata(key: Option<&str>, query: &[(&str, &str)]) -> Result<Value> {
    let mut url = Url::parse(&format!("{HOST}/api/pets")).map_err(|_| failed())?;
    if let Some(k) = key {
        url.path_segments_mut().map_err(|_| failed())?.push(k);
    }
    if !query.is_empty() {
        url.query_pairs_mut().extend_pairs(query);
    }
    serde_json::from_slice(&fetch(url, 2 * 1024 * 1024).await?).map_err(|_| failed())
}
pub(in crate::admin) async fn browse(
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Json<Value>> {
    gate(&auth, &h, false).await?;
    let num = |key: &str, default: i32| {
        q.get(key)
            .and_then(|n| n.parse::<i32>().ok())
            .unwrap_or(default)
    };
    let page = num("page", 1).max(1);
    let size = num("pageSize", 20).clamp(5, 50);
    let data = metadata(
        None,
        &[
            ("page", &page.to_string()),
            ("pageSize", &size.to_string()),
            ("search", q.get("search").map_or("", String::as_str)),
        ],
    )
    .await?;
    let mut result = run("asset.browse", &data)?;
    result["page"] = json!(page);
    result["pageSize"] = json!(size);
    Ok(Json(result))
}
async fn download(src: &str) -> Result<Media> {
    let url = Url::parse(src).map_err(|_| invalid())?;
    if !allowed(&url) {
        return Err(invalid());
    }
    let bytes = fetch(url, 16 * 1024 * 1024).await?;
    let m = prepare("cursor", bytes)?;
    if m.ext == "jpg" {
        return Err(invalid());
    }
    Ok(m)
}
pub(crate) async fn lookup(key: &str) -> Result<Value> {
    let data = metadata(Some(key), &[]).await.unwrap_or_default();
    let mut pet = [&data["pet"], &data["data"], &data]
        .into_iter()
        .find(|p| {
            field(p, "id").eq_ignore_ascii_case(key) || field(p, "key").eq_ignore_ascii_case(key)
        })
        .cloned();
    if pet.is_none() {
        let result = metadata(None, &[("search", key), ("pageSize", "50")]).await?;
        pet = rows(&result["pets"])
            .iter()
            .chain(rows(&result["data"]))
            .find(|p| field(p, "id").eq_ignore_ascii_case(key))
            .cloned()
    }
    let p = pet.ok_or_else(missing)?;
    Ok(p)
}
pub(crate) async fn local_asset(url: &str) -> Result<(Vec<u8>, u32, u32)> {
    let m = download(url).await?;
    let bytes = if m.ext == "webp" {
        m.bytes
    } else {
        let decoded = image::load_from_memory(&m.bytes).map_err(|_| invalid())?;
        let mut out = std::io::Cursor::new(Vec::new());
        decoded
            .write_to(&mut out, image::ImageFormat::WebP)
            .map_err(|_| invalid())?;
        out.into_inner()
    };
    Ok((bytes, m.w, m.h))
}
fn get_key(b: &Value) -> &str {
    if !field(b, "key").is_empty() {
        return field(b, "key");
    }
    let url = field(b, "url").trim().split('?').next().unwrap_or("");
    url.trim_end_matches('/').rsplit('/').next().unwrap_or("")
}
pub(in crate::admin) async fn import(
    Extension(auth): Extension<Auth>,
    h: HeaderMap,
    raw: Body,
) -> Result<Json<Value>> {
    let c = gate(&auth, &h, true).await?;
    let plan_input = workspace::body(raw, 8192).await?;
    let b = &plan_input;
    let plan = run(
        "asset.pet",
        &json!({"key":get_key(b),"price":b["price"],"rarity":b["rarity"],"badUrl":!b["url"].is_null()&&!b["url"].is_string()}),
    )?;
    let key = field(&plan, "key");
    if key.is_empty() || key.len() > 50 {
        return Err(invalid());
    }
    let p = lookup(key).await?;
    let select = |keys: &[&str]| keys.iter().find_map(|k| p[*k].as_str()).unwrap_or("");
    let report = p.get("validationReport").unwrap_or(&p["validation_report"]);
    if !p["description"].is_null() && !p["description"].is_string()
        || !p["tags"].is_null()
            && !p["tags"]
                .as_array()
                .is_some_and(|tags| tags.iter().all(Value::is_string))
        || !report["cellSize"].is_null() && !report["cellSize"].is_string()
    {
        return Err(invalid());
    }
    let cell = run("asset.pet", &json!({"cell":report["cellSize"]}))?;
    let (fw, fh) = (
        cell["fw"].as_u64().ok_or_else(invalid)? as i32,
        cell["fh"].as_u64().ok_or_else(invalid)? as i32,
    );
    let sprite = download(select(&["spritesheetUrl", "spritesheet_url", "spriteUrl"])).await?;
    if sprite.w != fw as u32 * 8 || sprite.h != fh as u32 * 9 {
        return Err(invalid());
    }
    let poster = match select(&["posterUrl", "poster_url", "previewUrl"]) {
        "" => None,
        url => Some(download(url).await?),
    };
    let store = Storage::load()?;
    let stem = format!(
        "arc-portfolio/cursor-effects/{key}_{:032x}",
        u128::from_le_bytes(session::random()?)
    );
    let sprite_url = store
        .put(&format!("{stem}.{}", sprite.ext), &sprite.bytes)
        .await?;
    let poster_url = if let Some(m) = &poster {
        Some(
            store
                .put(&format!("{stem}_poster.{}", m.ext), &m.bytes)
                .await?,
        )
    } else {
        None
    };
    let name: String = select(&["displayName", "id", "key"])
        .chars()
        .take(50)
        .collect();
    let desc: String = field(&p, "description").chars().take(200).collect();
    let states = json!({"idle":0,"runRight":1,"runLeft":2,"waving":3,"jumping":4,"failed":5,"waiting":6,"running":7,"review":8});
    let (id,created,poster_url):(i32,bool,Option<String>)=sqlx::query_as("INSERT INTO cursor_effects(key,name,description,price,rarity,sprite_url,cols,rows,fps,frame_width,frame_height,scale,follow_easing,state_map,emoji,render_type,poster_url,enabled)
VALUES($1,$2,NULLIF($3,''),$4,$5,$6,8,9,10,$7,$8,96,0.13,$9,$10,'sprite_sheet',$11,true)
ON CONFLICT(key) DO UPDATE SET name=excluded.name,description=excluded.description,price=excluded.price,rarity=excluded.rarity,sprite_url=excluded.sprite_url,cols=8,rows=9,fps=10,frame_width=excluded.frame_width,frame_height=excluded.frame_height,scale=96,follow_easing=0.13,state_map=excluded.state_map,emoji=excluded.emoji,render_type='sprite_sheet',poster_url=COALESCE(excluded.poster_url,cursor_effects.poster_url),enabled=true RETURNING id,(xmax=0),poster_url")
.bind(key).bind(&name).bind(&desc).bind(plan["price"].as_i64().ok_or_else(invalid)? as i32).bind(field(&plan,"rarity")).bind(&sprite_url).bind(fw).bind(fh).bind(states.to_string()).bind(if p["tags"][0].as_str().is_some_and(|s|s.starts_with("🐱")){"🐱"}else{"👻"}).bind(poster_url).fetch_one(&c.db).await?;
    Ok(Json(
        json!({"dbId":id,"mode":if created{"insert"}else{"update"},"key":key,"name":name,"spriteUrl":sprite_url,"posterUrl":poster_url,"spriteBytes":sprite.bytes.len(),"posterBytes":poster.as_ref().map_or(0,|m|m.bytes.len()),"frameWidth":fw,"frameHeight":fh,"pet":{"id":key,"displayName":p["displayName"],"description":desc.chars().take(100).collect::<String>(),"tags":rows(&p["tags"]).iter().take(5).collect::<Vec<_>>(),"cellSize":report["cellSize"],"spritesheetBytes":report["spritesheetBytes"]}}),
    ))
}
#[test]
fn restrict_asset_origin() {
    for url in [
        "https://codex-pets.net.evil.invalid/assets/pets/c.png",
        "https://codex-pets.net/assets/pets/../../c.png",
        "http://codex-pets.net/assets/pets/c.png",
    ] {
        assert!(!allowed(&Url::parse(url).unwrap()))
    }
}
