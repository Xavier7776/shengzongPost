use super::*;
const VISITOR: &str = "mindstack:visitor_id";
const SESSION: &str = "mindstack:session_id";
fn active(raw: &str, now: f64) -> Option<&str> {
    let (sid, when) = raw.rsplit_once('|')?;
    let age = now - when.parse::<f64>().ok()?;
    (sid.len() == 36 && (0.0..1_800_000.).contains(&age)).then_some(sid)
}
// randomUUID is restricted to secure contexts. getRandomValues is also
// available when opening the site over HTTP on a local network.
fn visitor_uuid() -> Result<String, JsValue> {
    let mut bytes = [0u8; 16];
    win()
        .crypto()?
        .get_random_values_with_u8_array(&mut bytes)?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = format!("{:032x}", u128::from_be_bytes(bytes));
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}
pub(super) fn visit() -> Result<(), JsValue> {
    let w = win();
    let path = w.location().pathname()?;
    let lower = path.to_ascii_lowercase();
    if [
        "api",
        "admin",
        "study/questions",
        "dashboard",
        "profile",
        "login",
        "register",
        "forgot-password",
        "reset-password",
    ]
    .iter()
    .any(|p| lower == format!("/{p}") || lower.starts_with(&format!("/{p}/")))
    {
        return Ok(());
    }
    let storage = w.local_storage().ok().flatten();
    let get = |key| storage.as_ref()?.get_item(key).ok().flatten();
    let now = js_sys::Date::now();
    let visitor = get(VISITOR)
        .filter(|s| s.len() == 36)
        .map_or_else(visitor_uuid, Ok)?;
    let session = get(SESSION)
        .and_then(|s| active(&s, now).map(str::to_owned))
        .map_or_else(visitor_uuid, Ok)?;
    if let Some(s) = storage {
        let _ = s.set_item(VISITOR, &visitor);
        let _ = s.set_item(SESSION, &format!("{session}|{now}"));
    }
    let payload =
        json!({"visitorId":visitor,"sessionId":session,"path":path,"referrer":doc().referrer()})
            .to_string();
    let parts = js_sys::Array::of1(&payload.clone().into());
    let opt = web_sys::BlobPropertyBag::new();
    opt.set_type("application/json");
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&parts, &opt)?;
    let url = "/api/analytics/track";
    let nav = w.navigator();
    let beacon = js_sys::Reflect::get(&nav, &"sendBeacon".into()).is_ok_and(|v| v.is_function());
    if !beacon
        || !nav
            .send_beacon_with_opt_blob(url, Some(&blob))
            .unwrap_or(false)
    {
        let opts = web_sys::RequestInit::new();
        opts.set_method("POST");
        opts.set_body(&blob);
        js_sys::Reflect::set(&opts, &"keepalive".into(), &JsValue::TRUE)?;
        wasm_bindgen_futures::spawn_local(async move {
            let _ =
                wasm_bindgen_futures::JsFuture::from(w.fetch_with_str_and_init(url, &opts)).await;
        });
    }
    Ok(())
}
#[test]
fn sliding_session() {
    let raw = "00000000-0000-4000-8000-000000000000|100";
    assert!(active(raw, 1800099.).is_some());
    assert!(active(raw, 1800100.).is_none());
    assert!(active("bad", 0.).is_none());
}
