#![deny(unsafe_op_in_unsafe_fn)]

pub mod video;
use serde_json::Value;
#[cfg(feature = "server")]
mod api;
#[cfg(feature = "server")]
mod articles;
#[cfg(feature = "server")]
mod assets;
#[cfg(any(feature = "web", feature = "server", feature = "planner", test))]
mod calendar;
#[cfg(any(feature = "web", feature = "server", test))]
mod desk;
#[cfg(feature = "server")]
mod http;
#[cfg(feature = "server")]
mod identity;
#[cfg(feature = "server")]
mod insights;
#[cfg(feature = "server")]
mod learning;
#[cfg(any(feature = "planner", feature = "server", test))]
mod notebook;
#[cfg(feature = "planner")]
mod planner;
#[cfg(feature = "server")]
mod private;
#[cfg(feature = "planner")]
mod review;
#[cfg(any(feature = "web", feature = "server", test))]
mod search;
#[cfg(feature = "server")]
mod server;
#[cfg(feature = "server")]
mod site;
#[cfg(any(feature = "planner", feature = "server", test))]
mod study;
#[cfg(any(
    feature = "web",
    feature = "panels",
    feature = "server",
    feature = "planner"
))]
mod ui;
#[cfg(feature = "web")]
mod web;

type Reply = Result<Value, &'static str>;

// The web and server builds deliberately expose different commands. Each call
// is synchronous. No session, connection or editor state lives in the module.
pub fn dispatch(op: &str, data: &Value) -> Reply {
    match op {
        #[cfg(feature = "server")]
        "ui.admin" => ui::admin::render(data),
        #[cfg(feature = "server")]
        "ui.login" => ui::admin::login(data),
        #[cfg(feature = "server")]
        "admin.entry" => ui::admin::entry(data),
        #[cfg(feature = "web")]
        "admin.filter" => ui::blog::admin(data),
        #[cfg(feature = "planner")]
        "review.interval" => review::interval(data),
        #[cfg(feature = "planner")]
        "review.settings" => Ok(review::settings(data).into()),
        #[cfg(feature = "planner")]
        "review.schedule" => review::schedule(data),
        #[cfg(feature = "planner")]
        "practice.candidates" => review::candidates(data),
        #[cfg(feature = "planner")]
        "practice.draw" => review::draw(data),
        #[cfg(feature = "server")]
        "insights.diagnose" => insights::diagnose(data),
        #[cfg(feature = "server")]
        "insights.recommend" => insights::recommend(data),
        #[cfg(feature = "server")]
        "insights.digest" => insights::digest(data),
        #[cfg(feature = "planner")]
        "ui.overview" => ui::overview::render(data),
        #[cfg(feature = "planner")]
        "plan.schedule" => planner::schedule(data),
        #[cfg(any(feature = "web", feature = "server"))]
        "search.parse" => search::parse(data),
        #[cfg(any(feature = "planner", feature = "server"))]
        "study.plan" => Ok(study::plan(data).unwrap_or(Value::Null)),
        #[cfg(any(feature = "planner", feature = "server"))]
        "study.day" => Ok(study::day(data).unwrap_or(Value::Null)),
        #[cfg(any(feature = "planner", feature = "server"))]
        "study.android" => Ok(notebook::android(data).unwrap_or(Value::Null)),
        #[cfg(any(feature = "planner", feature = "server"))]
        "question.draft" => Ok(notebook::question(data).unwrap_or(Value::Null)),
        #[cfg(any(feature = "planner", feature = "server"))]
        "note.draft" => Ok(notebook::draft(data).into()),
        #[cfg(any(feature = "planner", feature = "server"))]
        "study.entry" => Ok(study::entry(data, false).unwrap_or(Value::Null)),
        #[cfg(any(feature = "planner", feature = "server"))]
        "study.identified" => Ok(study::entry(data, true).unwrap_or(Value::Null)),
        #[cfg(feature = "web")]
        "desk.grade" => Ok(desk::valid_grade(data).into()),
        #[cfg(feature = "web")]
        "desk.batch" => Ok(desk::valid_batch(data).into()),
        #[cfg(feature = "web")]
        "blog.select" => ui::blog::select(data),
        #[cfg(feature = "web")]
        "ui.pagination" => ui::blog::pagination(data),
        #[cfg(feature = "server")]
        "ui.home" => ui::reading::home(),
        #[cfg(feature = "server")]
        "ui.section" => ui::reading::section(data),
        #[cfg(feature = "server")]
        "ui.reader" => ui::reading::reader(data),
        #[cfg(feature = "server")]
        "ui.header" => ui::reading::header(data),
        #[cfg(feature = "server")]
        "ui.discussion" => ui::reading::discussion(),
        #[cfg(feature = "server")]
        "ui.adjacent" => ui::reading::adjacent(data),
        #[cfg(feature = "web")]
        "ui.hero" => ui::hero::render(data),
        #[cfg(feature = "web")]
        "hero.action" => ui::hero::action(data),
        #[cfg(feature = "web")]
        "reader.key" => ui::blog::shortcut(data),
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
        "ui.desk" => ui::workspace::render(data),
        #[cfg(feature = "web")]
        "desk.navigate" => ui::workspace::navigate(data),
        #[cfg(feature = "web")]
        "desk.view" => Ok(desk::view(data.as_str().unwrap_or_default()).into()),
        #[cfg(feature = "web")]
        "search.history" => web::history(data),
        #[cfg(feature = "web")]
        "ui.search" => ui::search(data),
        #[cfg(feature = "web")]
        "ui.results" => ui::results::render(data),
        #[cfg(feature = "panels")]
        "ui.notifications" => ui::notifications::render(data),
        #[cfg(feature = "panels")]
        "notifications.action" => ui::notifications::action(data),
        #[cfg(feature = "panels")]
        "ui.shop" => ui::shop::page(data),
        #[cfg(feature = "panels")]
        "ui.discovery" => ui::discover::tabs(data),
        #[cfg(feature = "panels")]
        "ui.gallery" => ui::discover::controls(data),
        #[cfg(feature = "panels")]
        "gallery.select" => ui::discover::gallery(data),
        #[cfg(feature = "panels")]
        "skills.select" => ui::discover::skills(data),
        #[cfg(feature = "panels")]
        "trending.rank" => ui::discover::ranking(data),
        #[cfg(feature = "panels")]
        "ui.products" => ui::shop::products(data),
        #[cfg(feature = "panels")]
        "shop.action" => ui::shop::action(data),
        #[cfg(feature = "server")]
        "api.access" => api::access(data),
        #[cfg(feature = "server")]
        "api.begin" => api::begin(data),
        #[cfg(feature = "server")]
        "api.finish" => api::finish(data),
        #[cfg(feature = "server")]
        "api.failure" => api::failure(data),
        #[cfg(feature = "server")]
        "http.guard" => http::guard(data),
        #[cfg(feature = "server")]
        "desk.sync" => http::sync(data),
        #[cfg(feature = "server")]
        "desk.read" => http::read(data),
        #[cfg(feature = "server")]
        "private.request" => private::request(data),
        #[cfg(feature = "server")]
        "private.read" => private::read(data),
        #[cfg(feature = "server")]
        "private.device" => private::device(data),
        #[cfg(feature = "server")]
        "asset.format" => Ok(assets::kind(data).into()),
        #[cfg(feature = "server")]
        "asset.policy" => assets::policy(data),
        #[cfg(feature = "server")]
        "asset.upload" => assets::upload(data),
        #[cfg(feature = "server")]
        "asset.pet" => assets::pet(data),
        #[cfg(feature = "server")]
        "asset.browse" => assets::browse(data),
        #[cfg(feature = "server")]
        "site.research" => site::research(data),
        #[cfg(feature = "server")]
        "site.profile" => site::profile(data),
        #[cfg(feature = "server")]
        "site.reports" => site::reports(data),
        #[cfg(feature = "server")]
        "site.visit" => site::visit(data),
        #[cfg(feature = "server")]
        "site.download" => site::download(data),
        #[cfg(feature = "server")]
        "site.contact" => site::contact(data),
        #[cfg(feature = "server")]
        "identity.register" => identity::registration(data),
        #[cfg(feature = "server")]
        "identity.verify" => identity::verify(data),
        #[cfg(feature = "server")]
        "identity.password" => identity::password(data),
        #[cfg(feature = "server")]
        "identity.session" => identity::session(data),
        #[cfg(feature = "server")]
        "learning.command" => learning::command(data),
        #[cfg(feature = "server")]
        "learning.question" => learning::question(data),
        #[cfg(feature = "server")]
        "learning.proposal" => learning::proposal(data),
        #[cfg(feature = "server")]
        "learning.edition" => learning::edition(data),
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
