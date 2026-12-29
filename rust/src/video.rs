//! Only an exact provider and an opaque id may contribute to a frame URL.
pub fn embed(raw: &str) -> Option<String> {
    let input = raw.trim().strip_prefix("https://")?;
    let (host, tail) = input.split_once('/')?;
    let path = tail.split(['?', '#']).next()?;
    let param = |name: &str| {
        tail.split_once('?')?
            .1
            .split('#')
            .next()?
            .split('&')
            .find_map(|p| p.strip_prefix(name))
    };
    let id = match host {
        "youtu.be" => path,
        "www.youtube.com" | "youtube.com" | "m.youtube.com" => {
            if path == "watch" {
                param("v=")?
            } else {
                path.strip_prefix("embed/")
                    .or_else(|| path.strip_prefix("shorts/"))?
            }
        }
        "player.bilibili.com" | "www.bilibili.com" | "bilibili.com" | "m.bilibili.com" => {
            let bv = if host == "player.bilibili.com" && path == "player.html" {
                param("bvid=")?
            } else {
                path.strip_prefix("video/")?.trim_end_matches('/')
            };
            return (bv.starts_with("BV")
                && (6..=32).contains(&bv.len())
                && bv.bytes().all(|b| b.is_ascii_alphanumeric()))
            .then(|| format!("https://player.bilibili.com/player.html?bvid={bv}&autoplay=0"));
        }
        _ => return None,
    };
    (id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)))
    .then(|| format!("https://www.youtube.com/embed/{id}"))
}
