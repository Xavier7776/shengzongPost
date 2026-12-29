use super::*;
use crate::admin::media::pets;

fn valid(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 50
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}
async fn sync(db: &PgPool, dir: &Path, key: &str, poster: bool, insert: bool) -> Job<()> {
    if !valid(key) {
        return Err("无效素材名称".into());
    }
    let p = pets::lookup(key).await.map_err(|e| e.1)?;
    let names = if poster {
        ["posterUrl", "poster_url", "previewUrl"]
    } else {
        ["spritesheetUrl", "spritesheet_url", "spriteUrl"]
    };
    let url = names
        .iter()
        .find_map(|k| p[*k].as_str())
        .ok_or("没有素材地址")?;
    let (bytes, w, h) = pets::local_asset(url).await.map_err(|e| e.1)?;
    let size = field(&p["validationReport"], "cellSize");
    let (fw, fh) = size
        .split_once('x')
        .and_then(|(a, b)| Some((a.parse::<i32>().ok()?, b.parse::<i32>().ok()?)))
        .unwrap_or((192, 208));
    if !poster
        && (!(1..=8192).contains(&fw)
            || !(1..=8192).contains(&fh)
            || w != fw as u32 * 8
            || h != fh as u32 * 9)
    {
        return Err("拼图尺寸不匹配".into());
    }
    let file = if poster {
        format!("{key}-poster.webp")
    } else {
        format!("{key}.webp")
    };
    let path = dir.join(&file);
    let tmp = dir.join(format!(".{file}.{}.part", std::process::id()));
    let mut output = fs::File::create_new(&tmp)?;
    std::io::Write::write_all(&mut output, &bytes)?;
    drop(output);
    fs::rename(tmp, path)?;
    let local = format!("/cursor-effects/{file}");
    let n = if poster {
        sqlx::query(
            "UPDATE cursor_effects SET poster_url=$1 WHERE key=$2 AND render_type='sprite_sheet'",
        )
        .bind(local)
        .bind(key)
        .execute(db)
        .await?
    } else if insert {
        let name = p["displayName"]
            .as_str()
            .or(p["name"].as_str())
            .unwrap_or(key);
        sqlx::query("INSERT INTO cursor_effects(key,name,description,sprite_url,render_type,frame_width,frame_height,cols,rows,fps) VALUES($1,$2,$3,$4,'sprite_sheet',$5,$6,8,9,10) ON CONFLICT(key) DO UPDATE SET sprite_url=excluded.sprite_url,frame_width=excluded.frame_width,frame_height=excluded.frame_height WHERE cursor_effects.render_type='sprite_sheet'").bind(key).bind(name).bind(field(&p,"description").chars().take(200).collect::<String>()).bind(local).bind(fw).bind(fh).execute(db).await?
    } else {
        sqlx::query("UPDATE cursor_effects SET sprite_url=$1,frame_width=$2,frame_height=$3 WHERE key=$4 AND render_type='sprite_sheet'").bind(local).bind(fw).bind(fh).bind(key).execute(db).await?
    };
    if n.rows_affected() != 1 {
        return Err("素材记录不存在".into());
    }
    Ok(())
}
pub(super) async fn execute(cmd: &str, args: &[String]) -> Job<Value> {
    let mut it = args.iter();
    let (mut key, mut all, mut insert) = (None, false, false);
    while let Some(flag) = it.next() {
        match flag.as_str() {
            "--dump" => {
                let k = it.next().filter(|k| valid(k)).ok_or("无效素材名称")?;
                return Ok(pets::lookup(k).await.map_err(|e| e.1)?);
            }
            "--key" => {
                key = Some(
                    it.next()
                        .filter(|k| valid(k))
                        .ok_or("无效素材名称")?
                        .to_owned(),
                )
            }
            "--all" => all = true,
            "--insert" => insert = true,
            _ => return Err("无效参数".into()),
        }
    }
    if insert && key.is_none() {
        return Err("--insert 需要 --key".into());
    }
    let dir = env::var_os("MINDSTACK_ROOT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            if Path::new("native").is_dir() {
                "native".into()
            } else {
                ".".into()
            }
        })
        .join("../public/cursor-effects");
    let db = pool().await?;
    fs::create_dir_all(&dir)?;
    let (mut saved, mut failed) = (0, 0);
    for poster in [false, true] {
        if poster && cmd == "cursor:sprites" || !poster && cmd == "cursor:posters" {
            continue;
        }
        let mut keys=sqlx::query_scalar::<_,String>("SELECT key FROM cursor_effects WHERE render_type='sprite_sheet' AND CASE WHEN $1::text IS NOT NULL THEN key=$1 WHEN $2 THEN $3 OR coalesce(poster_url,'')='' ELSE coalesce(sprite_url,'')='' END ORDER BY id").bind(&key).bind(poster).bind(all).fetch_all(&db).await?;
        if keys.is_empty()
            && let Some(k) = &key
        {
            if insert && !poster {
                keys.push(k.clone())
            } else {
                return Err("未找到指定素材".into());
            }
        }
        for k in keys {
            match sync(&db, &dir, &k, poster, insert).await {
                Ok(()) => saved += 1,
                Err(_) => {
                    failed += 1;
                    eprintln!("素材下载失败 {k}")
                }
            }
        }
    }
    if failed > 0 {
        return Err("部分素材未同步".into());
    }
    Ok(json!({"saved":saved,"failed":failed}))
}

#[tokio::test]
#[ignore = "requires a disposable PostgreSQL schema"]
async fn sync_sprite_and_poster() -> Job<()> {
    let db = super::fixtures(&["cursor_effects"]).await?;
    let dir = env::temp_dir().join(format!(
        "cursor-fixture-{}-{}",
        std::process::id(),
        Utc::now().timestamp_millis()
    ));
    fs::create_dir(&dir)?;
    for poster in [false, true] {
        sync(&db, &dir, "fixture-pet", poster, !poster).await?;
    }
    let (sprite,poster,w,h):(String,String,i32,i32)=sqlx::query_as("SELECT sprite_url,poster_url,frame_width::int,frame_height::int FROM cursor_effects WHERE key='fixture-pet'").fetch_one(&db).await?;
    assert_eq!((w, h), (2, 2));
    for (url, name) in [
        (sprite, "fixture-pet.webp"),
        (poster, "fixture-pet-poster.webp"),
    ] {
        assert_eq!(url, format!("/cursor-effects/{name}"));
        let path = dir.join(name);
        assert_eq!(
            image::guess_format(&fs::read(&path)?)?,
            image::ImageFormat::WebP
        );
        fs::remove_file(path)?;
    }
    fs::remove_dir(dir)?;
    Ok(())
}
