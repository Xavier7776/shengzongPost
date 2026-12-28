#![deny(unsafe_op_in_unsafe_fn)]

use serde_json::Value;
#[cfg(feature = "server")]
mod articles;
#[cfg(any(feature = "web", feature = "server", test))]
mod desk;
#[cfg(feature = "server")]
mod http;
#[cfg(feature = "planner")]
mod planner;
#[cfg(any(feature = "web", feature = "server", test))]
mod search;
#[cfg(feature = "server")]
mod server;
#[cfg(feature = "web")]
mod ui;
#[cfg(feature = "web")]
mod web;

type Reply = Result<Value, &'static str>;

// The web and server builds deliberately expose different commands. Each call
// is synchronous. No session, connection or editor state lives in the module.
pub fn dispatch(op: &str, data: &Value) -> Reply {
    match op {
        #[cfg(feature = "planner")]
        "plan.schedule" => planner::schedule(data),
        #[cfg(any(feature = "web", feature = "server"))]
        "search.parse" => search::parse(data),
        #[cfg(feature = "web")]
        "desk.grade" => Ok(desk::valid_grade(data).into()),
        #[cfg(feature = "web")]
        "desk.batch" => Ok(desk::valid_batch(data).into()),
        #[cfg(feature = "web")]
        "blog.select" => ui::blog::select(data),
        #[cfg(feature = "web")]
        "ui.pagination" => ui::blog::pagination(data),
        #[cfg(feature = "server")]
        "blog.stats" => articles::stats(data),
        #[cfg(feature = "server")]
        "blog.filter" => articles::filter(data),
        #[cfg(feature = "web")]
        "ui.day" => ui::day::render(data),
        #[cfg(feature = "web")]
        "ui.shell" => ui::shell(data),
        #[cfg(feature = "web")]
        "ui.nav" => ui::nav(data),
        #[cfg(feature = "web")]
        "ui.learning" => ui::learning(data),
        #[cfg(feature = "web")]
        "desk.view" => Ok(desk::view(data.as_str().unwrap_or_default()).into()),
        #[cfg(feature = "web")]
        "search.history" => web::history(data),
        #[cfg(feature = "web")]
        "ui.search" => ui::search(data),
        #[cfg(feature = "web")]
        "ui.results" => ui::results::render(data),
        #[cfg(feature = "server")]
        "http.guard" => http::guard(data),
        #[cfg(feature = "server")]
        "desk.sync" => http::sync(data),
        #[cfg(feature = "server")]
        "desk.read" => http::read(data),
        #[cfg(feature = "server")]
        "search.plan" => server::search_plan(data),
        #[cfg(feature = "server")]
        "search.result" => server::search_result(data),
        #[cfg(feature = "server")]
        "desk.manifest" => server::manifest(data),
        _ => Err("未知的操作"),
    }
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    use super::dispatch;
    use serde_json::{Value, json};
    use std::cell::RefCell;

    thread_local! {
        static BUFFER: RefCell<Vec<u8>> = const {RefCell::new(Vec::new())};
    }
    // Only these two symbols are exported by the module. The host receives a
    // view of a live Vec, never a raw allocation to free or a pointer to pass back.
    #[unsafe(no_mangle)]
    pub extern "C" fn input(len: usize) -> *mut u8 {
        BUFFER.with_borrow_mut(|buf| {
            buf.resize(len, 0);
            buf.as_mut_ptr()
        })
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn run() -> u64 {
        BUFFER.with_borrow_mut(|buf| {
            let result = serde_json::from_slice::<(String, Value)>(buf)
                .map_err(|_| "数据格式无效")
                .and_then(|(op, data)| dispatch(&op, &data));
            let reply = match result {
                Ok(data) => json!([null, data]),
                Err(msg) => json!([msg, null]),
            };
            buf.clear();
            serde_json::to_writer(&mut *buf, &reply).expect("serialize JSON");
            ((buf.as_ptr() as u64) << 32) | (buf.len() as u64)
        })
    }
}
