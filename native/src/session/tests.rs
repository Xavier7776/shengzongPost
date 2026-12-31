use super::*;
use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use tower::ServiceExt;
const ORIGIN: &str = "https://native.example.invalid";
const RECORDS: &str = "/api/admin/study-records";
const PLAN: &str = "/api/admin/study-plan";
const SYNC: &str = "/api/admin/study-sync";
const MOBILE: &str = "/api/study-sync";
fn config(db: PgPool) -> Config {
    Config {
        db,
        origin: ORIGIN.into(),
        secret: "isolated-fixture-for-session-tests".into(),
        throttle: B64.encode(random::<32>().ok().unwrap()),
    }
}
#[tokio::test]
async fn cookie_validation() {
    let c = config(
        PgPoolOptions::new()
            .connect_lazy("postgres://localhost:1/unused")
            .unwrap(),
    );
    let now = Utc::now().timestamp();
    let data = json!({"exp":now+60,"dbId":"1"});
    let token = c.encode(&data).ok().unwrap();
    assert_eq!(c.decode(&token), Some(data));
    assert!(c.decode(&(token + "x")).is_none());
    for v in [
        json!({}),
        json!({"exp":now-1}),
        json!({"exp":now+60,"nbf":now+10}),
    ] {
        assert!(c.decode(&c.encode(&v).ok().unwrap()).is_none())
    }
    let mut headers = HeaderMap::new();
    headers.insert(header::COOKIE, HeaderValue::from_static("a=1; a=2"));
    assert_eq!(cookie(&headers, "a"), None);
    assert!(c.guard(&headers).is_err());
}
struct Client {
    site: Router,
    token: String,
}
impl Client {
    async fn request(&self, method: &str, path: &str, payload: Value, status: u16) -> String {
        let mut builder = Request::builder().method(method).uri(path);
        if path == MOBILE {
            if !self.token.is_empty() {
                builder = builder.header(header::AUTHORIZATION, format!("Bearer {}", self.token))
            }
        } else {
            builder = builder
                .header(header::COOKIE, &self.token)
                .header(header::ORIGIN, ORIGIN)
        }
        let reply = self
            .site
            .clone()
            .oneshot(builder.body(Body::from(payload.to_string())).unwrap())
            .await
            .unwrap();
        assert!(
            reply.headers()[header::CACHE_CONTROL]
                .to_str()
                .unwrap()
                .contains("no-store")
        );
        let actual = reply.status();
        let text = String::from_utf8(
            to_bytes(reply.into_body(), 2 * 1024 * 1024)
                .await
                .unwrap()
                .to_vec(),
        )
        .unwrap();
        assert_eq!(
            actual,
            status,
            "{method} {path} {}",
            text.chars().take(100).collect::<String>()
        );
        text
    }
    async fn post(&self, path: &str, data: Value, status: u16) -> Value {
        serde_json::from_str(&self.request("POST", path, data, status).await).unwrap()
    }
}
#[tokio::test]
#[ignore = "isolated PostgreSQL fixture only"]
async fn study_quiz_round_trip() {
    // A single session keeps every table local to this test, even with a populated fixture.
    let db = PgPoolOptions::new()
        .max_connections(1)
        .connect(&env::var("MINDSTACK_TEST_DATABASE_URL").unwrap())
        .await
        .unwrap();
    sqlx::raw_sql("CREATE TEMP TABLE users(id int PRIMARY KEY, email text, name text, password text, role text, avatar text);
        INSERT INTO users VALUES(1,'test@example.invalid','quiz','test','admin',null);
        CREATE TEMP TABLE auth_rate_limits(scope text, subject_hash text, window_started_at timestamptz, hit_count int, PRIMARY KEY(scope,subject_hash));
        SET search_path TO pg_temp;").execute(&db).await.unwrap();
    for schema in [
        include_str!("../../../supabase/migrations/058_study_records.sql"),
        include_str!("../../../supabase/migrations/059_study_device_sync.sql"),
        include_str!("../../../supabase/migrations/060_study_plan.sql"),
    ] {
        sqlx::raw_sql(schema).execute(&db).await.unwrap();
    }
    let c = Arc::new(config(db.clone()));
    let site = app(db.clone(), Path::new(env!("CARGO_MANIFEST_DIR")))
        .layer(Extension(Auth(Some(c.clone()))))
        .layer(Extension(ConnectInfo(
            "127.0.0.1:5200".parse::<SocketAddr>().unwrap(),
        )));
    let a=Client{site,token:format!("{}={}", c.name(),c.encode(&json!({"dbId":"1","role":"admin","email":"test@example.invalid","exp":Utc::now().timestamp()+120})).ok().unwrap())};
    let today = (Utc::now() + chrono::Duration::hours(8)).date_naive();
    let yesterday = today.pred_opt().unwrap().to_string();
    let unit = "java-28-recall";
    let directory = a.request("GET", "/study?exam=all", Value::Null, 200).await;
    assert_eq!(directory.matches("href=\"/study?exam=java-").count(), 91);
    let agent = a
        .request("GET", "/study?exam=agent", Value::Null, 200)
        .await;
    assert_eq!(agent.matches("href=\"/study?exam=java-").count(), 37);
    assert!(agent.contains("检查点") && agent.contains("MCP") && !agent.contains("集合选型"));
    let choices = a.request("GET", "/study?more=all", Value::Null, 200).await;
    assert_eq!(choices.matches("href=\"/study?more=lc-").count(), 100);
    for href in ["more=project-1", "more=hw-1", "more=free", "lesson=java-28"] {
        assert!(choices.contains(href));
    }
    a.request("GET", "/study?more=java-28-recall", Value::Null, 404)
        .await;
    let tomorrow = today.succ_opt().unwrap().to_string();
    let mut early = json!({"type":"create","entry":{"id":format!("web:early_{tomorrow}_first"),"date":tomorrow,"title":"线程安全与竞态条件 · 理解","track":"backend","minutes":30,"note":"","review":false,"outcome":"independent","recordedAt":1}});
    a.post(RECORDS, early.clone(), 409).await;
    early["entry"]["date"] = today.to_string().into();
    a.post(RECORDS, early.clone(), 200).await;
    early["entry"]["id"] = "web:00000000-0000-4000-8000-000000000001".into();
    early["entry"]["date"] = tomorrow.clone().into();
    early["entry"]["recordedAt"] = Utc::now().timestamp_millis().into();
    early["entry"]["title"] = "手写 Agent Loop：模型与工具调用 · 理解".into();
    a.post(RECORDS, early, 200).await;
    let credited = workspace::records(&db, 1).await.ok().unwrap();
    assert_eq!(rows(&credited).len(), 2);
    assert!(
        rows(&credited)
            .iter()
            .all(|r| r["date"] == today.to_string() && r["recordedAt"] != 1)
    );
    assert!(rows(&credited).iter().any(|r| r["plannedDate"] == tomorrow));
    let home = a.request("GET", "/study", Value::Null, 200).await;
    assert!(home.contains("已学 60 分钟") && home.contains("Agent 每日一题"));
    // Going beyond the goal should not lock the next selection or create work by browsing.
    for i in 0..3 {
        let item = a.request("GET", "/study?more=lc-1", Value::Null, 200).await;
        assert!(item.contains("打开题目") && item.contains("保存记录"));
        a.post(RECORDS,json!({"type":"create","entry":{"id":format!("web:more{i}"),"date":today.to_string(),"title":"1. 两数之和","track":"algorithm","minutes":30,"note":"","review":i>0,"outcome":"independent","recordedAt":Utc::now().timestamp_millis()}}),200).await;
    }
    let over = a.request("GET", "/study", Value::Null, 200).await;
    assert!(
        over.contains("已学 150 分钟") && over.contains("推荐下一项") && over.contains("自由记录")
    );
    let href = over
        .split_once("data-suggestion href=\"")
        .unwrap()
        .1
        .split_once('"')
        .unwrap()
        .0;
    let suggested = a.request("GET", href, Value::Null, 200).await;
    assert!(suggested.contains("data-record") && !suggested.contains("data-questions"));
    let optional = a
        .request("GET", "/study?more=project-1", Value::Null, 200)
        .await;
    assert!(optional.contains("验收标准") && optional.contains("保存记录"));
    let free = a.request("GET", "/study?more=free", Value::Null, 200).await;
    assert!(free.contains("学习内容（必填）") && free.contains("保存记录"));
    assert_eq!(
        rows(&workspace::records(&db, 1).await.ok().unwrap()).len(),
        5
    );
    sqlx::query("DELETE FROM study_records WHERE user_id=1")
        .execute(&db)
        .await
        .unwrap();
    let lesson = a
        .request("GET", "/study?lesson=java-28", Value::Null, 200)
        .await;
    assert!(
        lesson.contains("过程图解")
            && lesson.contains("章节考试")
            && lesson.contains("java AgentLoop.java")
    );
    let source = a
        .request("GET", "/study?source=java-28", Value::Null, 200)
        .await;
    assert!(source.starts_with("import java.util") && source.contains("public static void main"));
    let paper = a
        .request("GET", "/study?exam=java-28&n=1", Value::Null, 200)
        .await;
    assert!(
        paper.contains("用 Java 手写")
            && paper.contains("name=\"exam\"")
            && !paper.contains("class AgentLoop")
    );
    let exam = json!({"type":"answer","exam":true,"unit":unit,"variant":0,"entry":{"date":today.to_string(),"minutes":9,"id":"web:extra","note":"for (;;) break;"}});
    let mut invalid = exam.clone();
    invalid["variant"] = 99.into();
    a.post(RECORDS, invalid, 409).await;
    assert_eq!(a.post(RECORDS, exam, 200).await["graded"], true);
    let graded = a.request("GET", "/study", Value::Null, 200).await;
    assert!(graded.contains("AI 批改 · 65 分") && graded.contains("回看图解与代码"));
    sqlx::query("DELETE FROM study_records WHERE id='web:extra'")
        .execute(&db)
        .await
        .unwrap();
    a.post(RECORDS,json!({"type":"create","entry":{"id":"web:lesson","title":"手写 Agent Loop：模型与工具调用 · 理解","track":"ai","minutes":30,"review":false,"outcome":"independent","date":yesterday,"note":"","recordedAt":1}}),200).await;
    let before = a.request("GET", "/study", Value::Null, 200).await;
    assert!(before.contains("提交回答") && !before.contains("class AgentLoop"));
    let payload = json!({"type":"answer","unit":unit,"variant":0,"entry":{"date":today.to_string(),"minutes":15,"id":"web:answer","note":"while (step < max) { model(); }"}});
    let mut blank = payload.clone();
    blank["entry"]["note"] = "  ".into();
    a.post(RECORDS, blank, 400).await;
    assert_eq!(a.post(RECORDS, payload.clone(), 200).await["graded"], true);
    a.post(RECORDS, payload, 409).await;
    let after = a.request("GET", "/study", Value::Null, 200).await;
    assert!(after.contains("class AgentLoop") && after.contains("AI 批改 · 65 分 · 部分掌握"));
    assert!(after.contains(&(today + chrono::Duration::days(2)).to_string()));
    assert!(!after.contains("data-grade="));
    assert_eq!(
        a.post(RECORDS, json!({"type":"regrade","id":"web:answer"}), 200)
            .await["graded"],
        false
    );
    let mut entry = workspace::records(&db, 1).await.ok().unwrap()[0].clone();
    assert_eq!(entry["id"], "web:answer");
    assert_eq!(entry["outcome"], "hinted");
    assert_eq!(entry["revision"], 2);
    assert!(
        field(&entry, "note").contains("while (step < max)")
            && field(&entry, "note").contains("用 Java 手写")
    );
    entry["outcome"] = "independent".into();
    let patch =
        json!({"type":"update","id":entry["id"],"revision":entry["revision"],"entry":entry});
    a.post(RECORDS, patch.clone(), 200).await;
    a.post(RECORDS, patch, 409).await;
    let log = workspace::records(&db, 1).await.ok().unwrap();
    assert_eq!(rows(&log).len(), 2);
    assert_eq!(log[0]["outcome"], "independent");
    assert_eq!(log[0]["note"], entry["note"]);
    for (i, answer) in ["暂时失败", "格式错误"].iter().enumerate() {
        sqlx::query("DELETE FROM study_records WHERE user_id=1 AND review")
            .execute(&db)
            .await
            .unwrap();
        let id = format!("web:retry{i}");
        let payload = json!({"type":"answer","unit":unit,"variant":0,"entry":{"date":today.to_string(),"minutes":15,"id":id,"note":answer}});
        assert_eq!(a.post(RECORDS, payload, 200).await["graded"], false);
        let html = a.request("GET", "/study", Value::Null, 200).await;
        assert!(html.contains("重新批改") && html.contains("保存自评"));
        let saved = workspace::records(&db, 1).await.ok().unwrap();
        assert!(field(&saved[0], "note").ends_with(answer));
        assert_eq!(saved[0]["outcome"], "again");
    }
}

#[tokio::test]
#[ignore = "isolated PostgreSQL fixture only"]
async fn accounts_records_workbook_and_devices() {
    let _guard = crate::tests::DATABASE.lock().await;
    let db = PgPool::connect(&env::var("MINDSTACK_TEST_DATABASE_URL").unwrap())
        .await
        .unwrap();
    let c = Arc::new(config(db.clone()));
    let site = app(db.clone(), Path::new(env!("CARGO_MANIFEST_DIR")))
        .layer(Extension(Auth(Some(c.clone()))))
        .layer(Extension(ConnectInfo(
            "127.0.0.1:5200".parse::<SocketAddr>().unwrap(),
        )));
    let client = |id: i32| {
        Client{site:site.clone(),token:format!("{}={}",c.name(),c.encode(&json!({"dbId":id.to_string(),"role":"admin",
        "exp":Utc::now().timestamp()+120,"email":format!("qa{id}@example.invalid"),"passwordStamp":c.stamp(id,"fixture")})).ok().unwrap())}
    };
    for id in [901, 902] {
        sqlx::query("INSERT INTO users(id,name,email,password,role) VALUES($1,'fixture',$2,'fixture','admin')")
            .bind(id).bind(format!("qa{id}@example.invalid")).execute(&db).await.unwrap();
    }
    let a = client(901);
    let b = client(902);
    library_actions(
        &a,
        &b,
        &Client {
            site: site.clone(),
            token: String::new(),
        },
    )
    .await;
    account_actions(&a, &b, &db).await;
    shop_actions(&a, &b, &db).await;
    let guest = Client {
        site: site.clone(),
        token: String::new(),
    };
    guest
        .request("GET", "/account-menu", Value::Null, 204)
        .await;
    let menu = a.request("GET", "/account-menu", Value::Null, 200).await;
    for marker in [
        "data-bell",
        "data-toggle-menu",
        "data-mobile-user",
        "data-mobile-logout",
        "data-drawer-user",
    ] {
        assert!(menu.contains(marker), "missing {marker}");
    }
    assert_eq!(menu.matches(r#"href="/admin""#).count(), 2);
    catalog_actions(&a, &guest).await;
    moderation_actions(&a, &guest, &db).await;
    community_actions(&a, &b, &guest, &db).await;
    service_actions(&a, &b, &guest, &db).await;
    crate::admin::publication::roundtrip(&db).await;
    media_actions(&a, &guest).await;
    a.request("GET", "/api/auth/providers", Value::Null, 200)
        .await;
    a.request("GET", "/api/auth/csrf", Value::Null, 200).await;
    a.post("/api/auth/dev-bypass", json!({}), 403).await;
    let pets = "/api/admin/shop/pets/import";
    guest.post(pets, json!({}), 401).await;
    a.request(
        "GET",
        "/api/admin/shop/pets/browse?pageSize=500",
        Value::Null,
        200,
    )
    .await;
    for mode in ["insert", "update"] {
        assert_eq!(
            a.post(
                pets,
                json!({"url":"https://codex-pets.net/#/pets/fixture-pet"}),
                200
            )
            .await["mode"],
            mode
        )
    }
    sqlx::query("DELETE FROM cursor_effects WHERE key='fixture-pet'")
        .execute(&db)
        .await
        .unwrap();
    guest.request("GET", "/study", Value::Null, 307).await;
    guest.request("GET", "/notes", Value::Null, 200).await;
    guest
        .request("GET", "/admin/login?from=study", Value::Null, 200)
        .await;
    guest
        .request(
            "GET",
            "/api/auth/callback/github?code=fixture&state=wrong",
            Value::Null,
            401,
        )
        .await;
    guest
        .request("GET", "/api/auth/verify?token=bad", Value::Null, 307)
        .await;
    guest
        .post(
            "/api/auth/register",
            json!({"email":"bad","name":"fixture","password":"a"}),
            400,
        )
        .await;
    guest
        .post(
            "/api/user/forgot-password",
            json!({"email":"missing-fixture@example.invalid"}),
            200,
        )
        .await;
    let token = "a".repeat(64);
    sqlx::query(
        "UPDATE users SET verify_token=$1,token_expires=now()+interval '1 hour' WHERE id=902",
    )
    .bind(identity::token_hash(&c, &token))
    .execute(&db)
    .await
    .unwrap();
    guest
        .request(
            "GET",
            &format!("/api/auth/verify?token={token}"),
            Value::Null,
            307,
        )
        .await;
    assert!(
        sqlx::query_scalar::<_, bool>(
            "SELECT verified AND verify_token IS NULL FROM users WHERE id=902"
        )
        .fetch_one(&db)
        .await
        .unwrap()
    );
    guest.request("GET", RECORDS, Value::Null, 401).await;
    let landing = a
        .site
        .clone()
        .oneshot(
            Request::builder()
                .uri("/notes")
                .header(header::COOKIE, &a.token)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(landing.status(), StatusCode::TEMPORARY_REDIRECT);
    assert_eq!(landing.headers()[header::LOCATION], "/study");
    let overview = a.request("GET", "/notes?overview", Value::Null, 200).await;
    assert!(overview.contains("学习主页") && overview.contains("data-overview"));
    let html = a.request("GET", "/study", Value::Null, 200).await;
    assert!(
        html.contains("data-study-banner")
            && html.contains("data-upcoming")
            && !html.contains("data-confetti")
    );
    let entry = json!({"id":"web:original","title":"私人学习","minutes":30,"outcome":"independent","date":"2026-12-20","note":"<script>private</script>","track":"other","review":false,"recordedAt":40});
    a.post(
        RECORDS,
        json!({"type":"create","actor":902,"entry":entry}),
        200,
    )
    .await;
    let read = a.request("GET", RECORDS, Value::Null, 200).await;
    assert!(read.contains("私人学习"));
    assert!(
        !b.request("GET", RECORDS, Value::Null, 200)
            .await
            .contains("私人学习")
    );
    let patch = json!({"type":"update","id":"web:original","revision":1,"entry":entry});
    b.post(RECORDS, patch.clone(), 409).await;
    a.post(RECORDS, patch.clone(), 200).await;
    a.post(RECORDS, patch, 409).await;
    a.post(
        RECORDS,
        json!({"type":"delete","id":"web:original","revision":2}),
        200,
    )
    .await;
    let plan = json!({"snapshot":{"startDate":"2026-12-20","weekdayMinutes":90,"weekendMinutes":150,"sundayRest":false,"days":{}},"revision":0});
    a.request("PUT", PLAN, plan.clone(), 200).await;
    a.request("PUT", PLAN, plan, 409).await;
    let sheet = json!({"snapshot":{"id":"sheet","name":"book","sheetOrder":["tab"],"sheets":{"tab":{"id":"tab","columnCount":2,"rowCount":3}}},"revision":0});
    let path = "/api/research/workbook";
    a.request("PUT", path, sheet.clone(), 200).await;
    a.request("PUT", path, sheet, 409).await;
    assert!(
        b.request("GET", path, Value::Null, 200)
            .await
            .contains("null")
    );
    let code = a.post(SYNC, json!({"action":"pair"}), 200).await;
    let claim = json!({"action":"pair","code":code["code"],"name":"测试手机"});
    let token = guest.post(MOBILE, claim.clone(), 200).await;
    guest.post(MOBILE, claim, 401).await;
    let phone = Client {
        site: site.clone(),
        token: field(&token, "token").into(),
    };
    let batch = json!({"action":"records","records":[{"unitId":"java-1-read","id":"mobile","timestamp":95,"date":"2026-12-20","outcome":"INDEPENDENT","minutes":30,"note":"","review":false}]});
    assert_eq!(phone.post(MOBILE, batch.clone(), 200).await["inserted"], 1);
    assert_eq!(phone.post(MOBILE, batch.clone(), 200).await["inserted"], 0);
    a.post(
        RECORDS,
        json!({"type":"delete","id":"android:mobile","revision":1}),
        200,
    )
    .await;
    assert_eq!(phone.post(MOBILE, batch.clone(), 200).await["inserted"], 0);
    assert!(
        a.request("GET", SYNC, Value::Null, 200)
            .await
            .contains("测试手机")
    );
    a.post(SYNC, json!({"action":"revoke"}), 200).await;
    phone.post(MOBILE, batch, 401).await;
    sqlx::query(
        "UPDATE users SET verify_token=$1,token_expires=now()+interval '5 minutes' WHERE id=902",
    )
    .bind(identity::token_hash(&c, "345678"))
    .execute(&db)
    .await
    .unwrap();
    let change = json!({"code":"345678","newPassword":"changed-fixture-password"});
    guest
        .request("PATCH", "/api/user/password", change.clone(), 401)
        .await;
    b.request("PATCH", "/api/user/password", change, 200).await;
    b.request("GET", "/api/user/profile", Value::Null, 401)
        .await;
    sqlx::query("UPDATE users SET role='user' WHERE id=901")
        .execute(&db)
        .await
        .unwrap();
    a.request("GET", RECORDS, Value::Null, 401).await;
    a.request("GET", path, Value::Null, 200).await;
    sqlx::query(
        "UPDATE users SET verify_token=$1,token_expires=now()+interval '5 minutes' WHERE id=901",
    )
    .bind(identity::token_hash(&c, "123456"))
    .execute(&db)
    .await
    .unwrap();
    let update =
        json!({"email":"qa901@example.invalid","code":"123456","newPassword":"fixture-password"});
    guest
        .request("PATCH", "/api/user/forgot-password", update.clone(), 200)
        .await;
    guest
        .request("PATCH", "/api/user/forgot-password", update, 400)
        .await;
    a.request("GET", path, Value::Null, 401).await;
    sqlx::query("DELETE FROM users WHERE id IN(901,902)")
        .execute(&db)
        .await
        .unwrap();
}

async fn account_actions(a: &Client, b: &Client, pool: &PgPool) {
    let id:String=sqlx::query_scalar("INSERT INTO notifications(user_id,title,content) VALUES(901,'测试通知','内容') RETURNING id::text").fetch_one(pool).await.unwrap();
    assert!(
        a.request("GET", "/notifications", Value::Null, 200)
            .await
            .contains("测试通知")
    );
    assert!(
        !b.request("GET", "/notifications", Value::Null, 200)
            .await
            .contains("测试通知")
    );
    let read = json!({"notification_id":id});
    assert_eq!(
        b.post("/api/notifications", read.clone(), 200).await["updated"],
        false
    );
    assert_eq!(
        a.post("/api/notifications", read, 200).await["updated"],
        true
    );
    a.post("/api/notifications/read-all", json!({}), 200).await;
    assert!(
        a.request("GET", "/api/notifications/unread-count", Value::Null, 200)
            .await
            .contains("\"count\":0")
    );
    let mark = "/api/bookmarks";
    a.post(mark, json!({"slug":"ci-draft"}), 404).await;
    for expected in [true, false, true] {
        assert_eq!(
            a.post(mark, json!({"slug":"ci-public"}), 200).await["bookmarked"],
            expected
        );
    }
    let likes = "/api/reactions";
    assert_eq!(
        a.post(likes, json!({"slug":"ci-public","type":"like"}), 200)
            .await["likes"],
        1
    );
    assert!(
        a.request("GET", "/api/user/liked-posts?userId=901", Value::Null, 200)
            .await
            .contains("ci-public")
    );
    assert_eq!(
        a.post(likes, json!({"slug":"ci-public","type":"dislike"}), 200)
            .await["userReaction"],
        "dislike"
    );
    let points = a.request("GET", "/api/points", Value::Null, 200).await;
    let value: Value = serde_json::from_str(&points).unwrap();
    assert_eq!(value["points"], 0);
    assert_eq!(rows(&value["history"]).len(), 4);
    assert_eq!(
        a.post("/api/follows", json!({"targetId":902}), 200).await["isFollowing"],
        true
    );
    assert_eq!(
        b.post("/api/follows", json!({"targetId":901}), 200).await["isMutual"],
        true
    );
    for path in [
        "/api/notifications?page=1",
        "/api/bookmarks",
        "/api/bookmarks?slug=ci-public",
        "/api/follows?userId=901&list=following",
        "/api/follows?userId=901&list=followers",
        "/api/user/posts?userId=1",
        "/api/reactions?slug=ci-public",
        "/api/research/points",
    ] {
        a.request("GET", path, Value::Null, 200).await;
    }
}

async fn shop_actions(a: &Client, b: &Client, db: &PgPool) {
    sqlx::query("INSERT INTO avatar_frames(id,key,name,price,css_key) VALUES (901,'frame901','金色光环',15,'golden_ring')").execute(db).await.unwrap();
    sqlx::query(
        "INSERT INTO cursor_effects(id,key,name,price) VALUES (901,'cursor901','测试光标',5)",
    )
    .execute(db)
    .await
    .unwrap();
    sqlx::query("UPDATE users SET points=20 WHERE id=901")
        .execute(db)
        .await
        .unwrap();
    let page = a.request("GET", "/shop", Value::Null, 200).await;
    assert!(page.contains("金色光环") && page.contains("测试光标"));
    let frames = "/api/shop/frames";
    let buy = "/api/shop/frames/purchase";
    let wear = "/api/shop/frames/equip";
    let item = json!({"frameId":901});
    b.post(buy, item.clone(), 400).await;
    b.post(wear, item.clone(), 400).await;
    let (first, second) = tokio::join!(
        a.post(buy, item.clone(), 200),
        a.post(buy, item.clone(), 200)
    );
    for result in [first, second] {
        assert_eq!(result["remainingPoints"], 5);
    }
    assert_eq!(
        a.post(wear, item.clone(), 200).await["equippedFrameId"],
        901
    );
    a.post(wear, json!({"frameId":null}), 200).await;
    sqlx::query("DELETE FROM user_frames WHERE user_id=901 AND frame_id=901")
        .execute(db)
        .await
        .unwrap();
    assert_eq!(a.post(buy, item, 200).await["remainingPoints"], 5);
    assert_eq!(
        a.post("/api/shop/cursors/purchase", json!({"effectId":901}), 200)
            .await["remainingPoints"],
        0
    );
    a.post("/api/shop/cursors/equip", json!({"effectId":901}), 200)
        .await;
    a.post("/api/shop/cursors/equip", json!({"effectId":null}), 200)
        .await;
    let balance: Value =
        serde_json::from_str(&a.request("GET", frames, Value::Null, 200).await).unwrap();
    assert_eq!(balance["purchased"], json!([901]));
    assert_eq!(balance["points"], 0);
    assert_eq!(sqlx::query_scalar::<_,i64>("SELECT count(*) FROM point_transactions WHERE user_id=901 AND reason IN('frame_purchase','cursor_purchase')").fetch_one(db).await.unwrap(),2);
    sqlx::query("DELETE FROM user_frames WHERE user_id=901")
        .execute(db)
        .await
        .unwrap();
    sqlx::query("DELETE FROM user_cursor_effects WHERE user_id=901")
        .execute(db)
        .await
        .unwrap();
    sqlx::query("DELETE FROM avatar_frames WHERE id=901")
        .execute(db)
        .await
        .unwrap();
    sqlx::query("DELETE FROM cursor_effects WHERE id=901")
        .execute(db)
        .await
        .unwrap();
}

async fn library_actions(a: &Client, b: &Client, guest: &Client) {
    const NOTES: &str = "/api/admin/notes";
    const BANK: &str = "/api/admin/questions";
    let id = "81bc1add-04e4-4a37-a913-957c2638d318";
    let qid = "ecc7adad-da2c-4b85-aec5-aad4c9faed45";
    let save = json!({"owner":901,"type":"save","id":id,"revision":0,"draft":{"title":"私人笔记","folder":"复习","quiz":[],"body":{"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"<script>attack</script>"}]}]}}});
    guest.post(NOTES, save.clone(), 401).await;
    b.post(NOTES, save.clone(), 401).await;
    assert_eq!(a.post(NOTES, save.clone(), 200).await["revision"], 1);
    let mut next = save.clone();
    next["revision"] = json!(1);
    assert_eq!(a.post(NOTES, next.clone(), 200).await["revision"], 2);
    a.post(NOTES, next, 409).await;
    b.request("GET", &format!("{NOTES}?id={id}"), Value::Null, 404)
        .await;
    let search = json!({"owner":901,"type":"search","query":"attack"});
    assert_eq!(
        a.post("/api/admin/notes/library", search, 200).await[0]["id"],
        id
    );
    let html = a
        .request("GET", &format!("/notes?id={id}"), Value::Null, 200)
        .await;
    assert!(
        html.contains("私人笔记")
            && html.contains("&lt;script&gt;")
            && !html.contains("<script>attack")
    );
    let folder = a
        .request(
            "GET",
            "/notes?list&folder=%E5%A4%8D%E4%B9%A0",
            Value::Null,
            200,
        )
        .await;
    assert!(folder.contains(&format!(r#"data-entry="{id}""#)));
    assert!(
        folder.contains("&lt;script&gt;attack&lt;/script&gt;")
            && !folder.contains("<script>attack")
    );
    let other = a
        .request("GET", "/notes?list&folder=empty", Value::Null, 200)
        .await;
    assert!(!other.contains("data-entry=") && !other.contains("attack"));
    assert!(other.contains("/notes?new&amp;folder=empty"));
    inbox_actions(a, b, id, save.clone()).await;
    let q = json!({"type":"save","owner":901,"id":qid,"revision":0,"noteId":id,"item":{"q":"个人测试题","a":"42","project":"计划"}});
    let mut foreign = q.clone();
    foreign["owner"] = json!(902);
    b.post(BANK, foreign, 409).await;
    assert_eq!(a.post(BANK, q.clone(), 200).await["revision"], 1);
    a.post(BANK, q, 409).await;
    let cmd = |op: &str, rev: i32| json!({"owner":901,"id":qid,"type":op,"revision":rev,"fav":true,"archived":false});
    for (rev, op) in ["mistake", "mastered", "mark"].iter().enumerate() {
        assert_eq!(
            a.post(BANK, cmd(op, rev as i32 + 1), 200).await["revision"],
            rev + 2
        );
    }
    guest
        .request("GET", "/study/questions", Value::Null, 307)
        .await;
    a.request("GET", "/study/questions", Value::Null, 307).await;
    for (user, visible) in [(a, true), (b, false)] {
        assert_eq!(
            user.request("GET", "/study?view=bank", Value::Null, 200)
                .await
                .contains("个人测试题"),
            visible
        );
    }
    desk_actions(a, b, qid, id).await;
    learning_actions(a, b, id, save).await;
    backup_actions(a, b).await;
    a.post(BANK, cmd("delete", 5), 200).await;
    a.post(
        NOTES,
        json!({"type":"delete","id":id,"owner":901,"revision":7}),
        200,
    )
    .await;
    a.request("GET", &format!("{NOTES}?id={id}"), Value::Null, 404)
        .await;
    let recovery = "/api/admin/notes/recovery";
    let trash = a
        .post(recovery, json!({"owner":901,"type":"trash"}), 200)
        .await;
    assert_eq!(trash[0]["id"], id);
    let restore = json!({"owner":901,"type":"restore","items":trash});
    b.post(recovery, restore.clone(), 401).await;
    let mut stale = restore.clone();
    stale["items"][0]["revision"] = json!(10);
    a.post(recovery, stale, 409).await;
    let restored = a.post(recovery, restore.clone(), 200).await;
    assert_eq!(restored["entries"][0]["id"], id);
    a.post(recovery, restore, 409).await;
    a.post(
        NOTES,
        json!({"type":"delete","id":id,"owner":901,"revision":restored["entries"][0]["revision"]}),
        200,
    )
    .await;
    let items = a
        .post(recovery, json!({"owner":901,"type":"trash"}), 200)
        .await;
    let wiped = a
        .post(
            recovery,
            json!({"owner":901,"type":"purge","items":items}),
            200,
        )
        .await;
    assert_eq!(wiped["trash"], json!([]));
}

async fn moderation_actions(a: &Client, guest: &Client, db: &PgPool) {
    let path = "/api/posts/qa-editor";
    guest.request("GET", "/admin", Value::Null, 307).await;
    guest.post("/api/posts", json!({}), 401).await;
    let new = json!({"slug":"qa-editor","title":"审核测试","author_id":902,"tags":["测试"],"content":"<p>draft</p><script>attack()</script>"});
    let v = a.post("/api/posts", new.clone(), 201).await;
    assert!(!v["content"].as_str().unwrap().contains("script"));
    assert_eq!(v["published"], false);
    guest.request("GET", path, Value::Null, 404).await;
    for p in [
        "/admin",
        "/admin/new",
        "/admin/edit/qa-editor",
        "/admin/comments",
        "/admin/reviews",
    ] {
        a.request("GET", p, Value::Null, 200).await;
    }
    a.request(
        "PATCH",
        path,
        json!({"published":true,"expected":v["updated_at"]}),
        200,
    )
    .await;
    a.request(
        "PATCH",
        path,
        json!({"title":"stale","expected":v["updated_at"]}),
        409,
    )
    .await;
    guest.request("GET", path, Value::Null, 200).await;
    let comment:i32=sqlx::query_scalar("INSERT INTO comments(post_slug,user_id,user_name,content) VALUES('qa-editor',902,'fixture','test') RETURNING id").fetch_one(db).await.unwrap();
    let url = format!("/api/comments/{comment}");
    let action = json!({"action":"approve"});
    guest.request("PATCH", &url, action.clone(), 401).await;
    let before: i32 = sqlx::query_scalar("SELECT points FROM users WHERE id=902")
        .fetch_one(db)
        .await
        .unwrap();
    for _ in 0..2 {
        a.request("PATCH", &url, action.clone(), 200).await;
    }
    let after: i32 = sqlx::query_scalar("SELECT points FROM users WHERE id=902")
        .fetch_one(db)
        .await
        .unwrap();
    assert_eq!(after, before + 5);
    a.request("DELETE", &url, Value::Null, 200).await;
    let edit:i32=sqlx::query_scalar("INSERT INTO post_edit_requests(post_slug,user_id,title,excerpt,content,tags) VALUES('qa-editor',902,'修订','','<p>new</p>',ARRAY['测试']) RETURNING id").fetch_one(db).await.unwrap();
    let url = format!("/api/edit-requests/all/{edit}");
    let approve = json!({"status":"approved"});
    a.request("PATCH", &url, approve.clone(), 200).await;
    a.request("PATCH", &url, approve, 409).await;
    assert!(
        a.request("GET", path, Value::Null, 200)
            .await
            .contains("修订")
    );
    let batch = "/api/posts/batch";
    for action in ["unpublish", "delete"] {
        let v = a
            .post(
                batch,
                json!({"action":action,"slugs":["qa-editor","qa-editor"]}),
                200,
            )
            .await;
        assert_eq!(v["count"], 1);
        guest.request("GET", path, Value::Null, 404).await;
    }
}

async fn catalog_actions(a: &Client, guest: &Client) {
    for path in [
        "/admin/slides",
        "/admin/projects",
        "/admin/shop",
        "/admin/shop?tab=frames",
        "/admin/gallery",
        "/admin/post-images",
        "/admin/analytics",
    ] {
        guest.request("GET", path, Value::Null, 307).await;
        a.request("GET", path, Value::Null, 200).await;
    }
    for path in [
        "/api/projects?admin=1",
        "/api/slides?admin=1",
        "/api/posts/image",
        "/api/admin/shop/cursors",
        "/api/admin/shop/frames",
        "/api/analytics/stats?range=all",
    ] {
        guest.request("GET", path, Value::Null, 401).await;
        a.request("GET", path, Value::Null, 200).await;
    }
    for (path, key, b) in [
        (
            "/api/projects",
            "project",
            json!({"name":"原生项目","slug":"native-fixture","enabled":false}),
        ),
        (
            "/api/slides",
            "slide",
            json!({"title":"幻灯","subtitle":"预览测试","img":"/logo.png"}),
        ),
        (
            "/api/admin/shop/frames",
            "frame",
            json!({"name":"边框","key":"native-fixture","price":6,"rarity":"common","css_key":"basic"}),
        ),
        (
            "/api/admin/shop/cursors",
            "effect",
            json!({"name":"效果","key":"native-fixture","price":6,"rarity":"common","render_type":"gif"}),
        ),
    ] {
        guest.post(path, b.clone(), 401).await;
        let v = a.post(path, b, 200).await;
        let url = format!("{path}/{}", v[key]["id"]);
        guest.request("DELETE", &url, Value::Null, 401).await;
        let result = a.request("PATCH", &url, json!({"enabled":true}), 200).await;
        assert!(result.contains("\"enabled\":true"));
        a.request("DELETE", &url, Value::Null, 200).await;
    }
}

async fn community_actions(a: &Client, b: &Client, guest: &Client, db: &PgPool) {
    for url in [
        "/dashboard",
        "/dashboard/edit",
        "/dashboard/new",
        "/profile",
    ] {
        guest.request("GET", url, Value::Null, 307).await;
        a.request("GET", url, Value::Null, 200).await;
    }
    for url in ["/profile/901", "/projects"] {
        guest.request("GET", url, Value::Null, 200).await;
    }
    let profile = "/api/user/profile";
    guest.request("GET", profile, Value::Null, 401).await;
    a.request(
        "PATCH",
        profile,
        json!({"name":"user","website":"javascript:bad"}),
        400,
    )
    .await;
    a.request("PATCH",profile,json!({"name":"作者","bio":"公开简介","phone":"private-phone","role":"user","tech_stack":["Rust"]}),200).await;
    let public = guest
        .request("GET", "/api/user/profile?id=901", Value::Null, 200)
        .await;
    assert!(
        public.contains("公开简介")
            && !public.contains("private-phone")
            && !public.contains("qa901@")
            && !public.contains("points")
    );
    for path in ["/profile/901?tab=history", "/profile/901?tab=bookmarks"] {
        let private = a.request("GET", path, Value::Null, 200).await;
        let other = b.request("GET", path, Value::Null, 200).await;
        assert!(private.contains("浏览记录") && private.contains("收藏夹"));
        assert!(!other.contains("浏览记录") && !other.contains("收藏夹"));
    }
    let preview = "/api/edit-requests/preview";
    guest
        .request("POST", preview, json!({"content":"test"}), 401)
        .await;
    let checked = b
        .post(
            preview,
            json!({"content":"<p>预览</p><script>bad()</script>"}),
            200,
        )
        .await;
    assert_eq!(checked["html"], "<p>预览</p>");
    let personal = a.request("GET", profile, Value::Null, 200).await;
    assert!(personal.contains("private-phone") && !personal.contains("password"));
    let path = "/api/edit-requests";
    let mut submission = json!({"post_slug":"__new__:qa-contributed","title":"编辑申请","content":"正文","user_id":902});
    let v = a.post(path, submission.clone(), 201).await;
    let rid = v["request"]["id"].as_i64().unwrap();
    assert_eq!(v["request"]["user_id"], 901);
    let mine = format!("{path}/my/{rid}");
    a.request("GET", &mine, Value::Null, 200).await;
    b.request("GET", &mine, Value::Null, 404).await;
    let decide = format!("{path}/all/{rid}");
    a.request(
        "PATCH",
        &decide,
        json!({"status":"rejected","admin_note":"补充信息"}),
        200,
    )
    .await;
    submission["from_id"] = json!(rid);
    b.post(path, submission.clone(), 409).await;
    let replacement = a.post(path, submission, 201).await;
    a.request("GET", &mine, Value::Null, 404).await;
    let decide = format!("{path}/all/{}", replacement["request"]["id"]);
    b.request("PATCH", &decide, json!({"status":"approved"}), 200)
        .await;
    let article = "/api/posts/qa-contributed";
    guest.request("GET", article, Value::Null, 404).await;
    a.request("PATCH", article, json!({"published":true}), 200)
        .await;
    a.request("GET", "/dashboard/edit/qa-contributed", Value::Null, 200)
        .await;
    b.request("GET", "/dashboard/edit/qa-contributed", Value::Null, 404)
        .await;
    let slug = "qa-contributed";
    b.post(
        path,
        json!({"post_slug":slug,"title":"他人文章","content":"不应提交"}),
        409,
    )
    .await;
    let comment = "/api/comments";
    let payload = json!({"post_slug":slug,"content":"测试评论","user_id":901,"user_name":"伪造"});
    guest.post(comment, payload.clone(), 401).await;
    b.post(comment, payload, 200).await;
    let (cid, owner, name): (i32, i32, String) =
        sqlx::query_as("SELECT id,user_id,user_name FROM comments WHERE post_slug=$1")
            .bind(slug)
            .fetch_one(db)
            .await
            .unwrap();
    assert_eq!(owner, 902);
    assert_ne!(name, "伪造");
    let like = json!({"commentId":cid});
    b.request("PATCH", comment, like.clone(), 404).await;
    a.request(
        "PATCH",
        &format!("{comment}/{cid}"),
        json!({"action":"approve"}),
        200,
    )
    .await;
    for liked in [true, false] {
        let r = b.request("PATCH", comment, like.clone(), 200).await;
        assert_eq!(serde_json::from_str::<Value>(&r).unwrap()["liked"], liked);
    }
    for awarded in [true, false] {
        let r = b.post("/api/posts/view", json!({"slug":slug}), 200).await;
        assert_eq!(r["pointsAdded"], awarded)
    }
    a.request("DELETE", &format!("{comment}/{cid}"), Value::Null, 200)
        .await;
    a.request("DELETE", article, Value::Null, 200).await;
    sqlx::query("DELETE FROM point_read_log WHERE user_id=902 AND post_slug='qa-contributed'")
        .execute(db)
        .await
        .unwrap();
    guest
        .post("/api/newsletter", json!({"email":"invalid"}), 400)
        .await;
    guest
        .post("/api/contact", json!({"message":"incomplete"}), 400)
        .await;
}

async fn service_actions(a: &Client, b: &Client, guest: &Client, db: &PgPool) {
    for path in [
        "/admin/learn",
        "/admin/learn/archive",
        "/admin/learn/archive?topic=rag&page=2",
    ] {
        a.request("GET", path, Value::Null, 200).await;
        guest.request("GET", path, Value::Null, 307).await;
    }
    guest.request("GET", "/learn", Value::Null, 307).await;
    guest
        .request("GET", "/api/research/ws-url", Value::Null, 401)
        .await;
    a.request("GET", "/api/research/ws-url", Value::Null, 200)
        .await;
    for path in ["/skills/research", "/skills/research?view=sheets"] {
        a.request("GET", path, Value::Null, 200).await;
        guest.request("GET", path, Value::Null, 200).await;
    }
    let pay = "/api/research/points";
    let payload = json!({"requestId":"5dc28b78-d831-4d0f-a963-0f76856fe959"});
    a.post(pay, json!({"requestId":"bad"}), 400).await;
    sqlx::query("UPDATE users SET points=2300 WHERE id=901")
        .execute(db)
        .await
        .unwrap();
    let (first, second) =
        tokio::join!(a.post(pay, payload.clone(), 200), a.post(pay, payload, 200));
    assert_eq!(first, second);
    assert_eq!(first["remaining"], 300);
    a.post(
        pay,
        json!({"requestId":"fed85561-83aa-446e-9e65-db696f07c941"}),
        402,
    )
    .await;
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM point_transactions WHERE user_id=901 AND reason='deep_research'"
        )
        .fetch_one(db)
        .await
        .unwrap(),
        1
    );
    let reports = "/api/research/reports";
    let r=a.post(reports,json!({"topic":"私有报告","user_id":902,"report_content":"private body","elapsed_seconds":8}),200).await;
    let path = format!("{reports}/{}", r["report"]["id"]);
    assert!(
        !a.request("GET", reports, Value::Null, 200)
            .await
            .contains("private body")
    );
    b.request("GET", &path, Value::Null, 404).await;
    b.request("DELETE", &path, Value::Null, 200).await;
    assert!(
        a.request("GET", &path, Value::Null, 200)
            .await
            .contains("private body")
    );
    a.request("DELETE", &path, Value::Null, 200).await;
    a.request("GET", &path, Value::Null, 404).await;
    let visitor = "81135c63-24c5-4383-915a-04640afd5e78";
    let mut visit = json!({"path":"/admin/learn?private=1","visitorId":visitor,"sessionId":"6e713efe-11a2-49ed-852a-55882e37bcd5"});
    let track = "/api/analytics/track";
    a.request("POST", track, visit.clone(), 204).await;
    visit["path"] = json!("/blog?private=1#details");
    visit["referrer"] = json!("https://example.org/source?secret=true");
    a.request("POST", track, visit, 204).await;
    let rows: Vec<(String, String)> =
        sqlx::query_as("DELETE FROM visitor_tracking WHERE visitor_id=$1 RETURNING path,referrer")
            .bind(visitor)
            .fetch_all(db)
            .await
            .unwrap();
    assert_eq!(
        rows,
        vec![("/blog".to_owned(), "https://example.org".to_owned())]
    );
    guest
        .request(
            "GET",
            "/api/download?url=https://example.org/private",
            Value::Null,
            403,
        )
        .await;
    guest
        .request("GET", "/api/download", Value::Null, 400)
        .await;
}

async fn inbox_actions(a: &Client, b: &Client, id: &str, mut draft: Value) {
    const PATH: &str = "/api/admin/notes/inbox";
    const NOTES: &str = "/api/admin/notes";
    let path = format!("{PATH}?history={id}&includeRemoved=1");
    draft["revision"] = 2.into();
    draft["draft"]["title"] = "新版".into();
    a.post(NOTES, draft, 200).await;
    let hidden = b.request("GET", &path, Value::Null, 200).await;
    assert!(!hidden.contains("私人笔记"));
    let cmd = json!({"owner":901,"type":"restore","target":id,"revision":3,"version":2});
    b.post(PATH, cmd.clone(), 401).await;
    assert_eq!(a.post(PATH, cmd.clone(), 200).await["revision"], 4);
    a.post(PATH, cmd, 409).await;
    let versions = a.request("GET", &path, Value::Null, 200).await;
    assert!(versions.contains("新版"));
    let img = "c212ee92-8b5d-45ae-9e3a-1bb4f122eeb7";
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgba8(2, 2)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let data = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png.into_inner())
    );
    let stage = json!({"type":"stage","owner":901,"image":data,"imageId":img});
    for _ in 0..2 {
        assert_eq!(a.post(PATH, stage.clone(), 200).await["pending"]["id"], img)
    }
    let analyze =
        json!({"owner":901,"inbox":true,"id":null,"last":null,"imageId":img,"style":"智能整理"});
    assert_eq!(
        a.post("/api/admin/notes/analyze", analyze, 200).await["action"],
        "new"
    );
    let mut keep =
        json!({"type":"keep","owner":901,"imageId":img,"target":id,"revision":3,"folder":""});
    a.post(PATH, keep.clone(), 409).await;
    assert!(a.request("GET", PATH, Value::Null, 200).await.contains(img));
    assert!(!b.request("GET", PATH, Value::Null, 200).await.contains(img));
    keep["revision"] = 4.into();
    assert_eq!(a.post(PATH, keep, 200).await["note"]["revision"], 5);
    assert!(!a.request("GET", PATH, Value::Null, 200).await.contains(img));
    assert_eq!(a.post(PATH, stage, 200).await["duplicate"]["id"], id);
    let detach = json!({"owner":901,"id":id,"type":"detach","revision":5,"imageId":img});
    assert_eq!(a.post(NOTES, detach, 200).await["revision"], 6);
    let history: Value =
        serde_json::from_str(&a.request("GET", &path, Value::Null, 200).await).unwrap();
    assert_eq!(history["removed"], 1);
    let recover = json!({"owner":901,"type":"restoreImages","target":id,"revision":6});
    assert_eq!(a.post(PATH, recover, 200).await["revision"], 7);
    assert!(
        a.request("GET", &format!("{NOTES}?id={id}"), Value::Null, 200)
            .await
            .contains(img)
    );
}

async fn desk_actions(a: &Client, b: &Client, qid: &str, id: &str) {
    let read = "/api/admin/desk-read";
    let sync = "/api/admin/desk-sync";
    let bank = json!({"owner":901,"view":"bank","known":{qid:4}});
    b.post(read, bank.clone(), 401).await;
    let data = a.post(read, bank, 200).await;
    assert_eq!(data["data"]["order"][0], qid);
    assert_eq!(data["data"]["changes"], json!([]));
    let note = json!({"owner":901,"view":"note","note":id,"revision":7});
    assert!(a.post(read, note, 200).await["data"]["note"].is_null());
    a.post(read, json!({"owner":901,"view":"home"}), 200).await;
    let query = json!({"owner":901,"type":"questions","ids":[qid]});
    assert_eq!(
        a.post(sync, query.clone(), 200).await["items"][0]["id"],
        qid
    );
    let mut unlink = json!({"owner":901,"type":"link","question":qid,"note":null,"previous":null});
    a.post(sync, unlink.clone(), 409).await;
    unlink["previous"] = id.into();
    a.post(sync, unlink, 200).await;
    let batch = json!({"owner":901,"type":"sync","grades":[{"id":qid,"count":1,"correct":1,"day":"2026-11-20"}],"links":{qid:id}});
    b.post(sync, batch.clone(), 401).await;
    for _ in 0..2 {
        assert!(a.post(sync, batch.clone(), 200).await["links"][qid].is_null())
    }
    assert_eq!(a.post(sync, query, 200).await["items"], json!([]));
    let grade = json!({"owner":901,"id":qid,"type":"mistake","revision":4,"recordPractice":true});
    a.post("/api/admin/questions", grade.clone(), 200).await;
    a.post("/api/admin/questions", grade, 409).await;
    let result = a
        .post(
            sync,
            json!({"owner":901,"type":"history","archive":true}),
            200,
        )
        .await;
    assert_eq!(result["questions"][0]["id"], qid);
    assert_eq!(
        rows(&result["practice"])
            .iter()
            .map(|r| r["count"].as_i64().unwrap())
            .sum::<i64>(),
        2
    );
}

async fn media_actions(a: &Client, guest: &Client) {
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgba8(3, 4)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let mut gif = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgba8(3, 4)
        .write_to(&mut gif, image::ImageFormat::Gif)
        .unwrap();
    let file = |bytes: &[u8], ext: &str, mime: &str| {
        let mut data=format!("--testing\r\nContent-Disposition: form-data; name=\"key\"\r\n\r\nqa-fixture\r\n--testing\r\nContent-Disposition: form-data; name=\"file\"; filename=\"sample.{ext}\"\r\nContent-Type: {mime}\r\n\r\n").into_bytes();
        data.extend(bytes);
        data.extend(b"\r\n--testing--\r\n");
        data
    };
    let upload = async |client: &Client, path: &str, actor: &str, raw: Vec<u8>, expected: u16| {
        let request = Request::builder()
            .method("POST")
            .uri(path)
            .header(header::ORIGIN, ORIGIN)
            .header(header::COOKIE, &client.token)
            .header("x-account-id", actor)
            .header(
                header::CONTENT_TYPE,
                "multipart/form-data; boundary=testing",
            )
            .header(header::CONTENT_LENGTH, raw.len())
            .body(Body::from(raw))
            .unwrap();
        let res = client.site.clone().oneshot(request).await.unwrap();
        let status = res.status();
        let data: Value =
            serde_json::from_slice(&to_bytes(res.into_body(), 65536).await.unwrap()).unwrap();
        assert_eq!(status, expected, "{path}: {data}");
        data
    };
    upload(guest, "/api/user/upload", "901", vec![], 401).await;
    upload(a, "/api/user/avatar", "902", vec![], 401).await;
    upload(
        a,
        "/api/user/avatar",
        "901",
        vec![0; 11 * 1024 * 1024 + 1],
        413,
    )
    .await;
    upload(
        a,
        "/api/posts/image",
        "901",
        file(b"bad", "png", "image/png"),
        400,
    )
    .await;
    for path in [
        "/api/posts/image",
        "/api/user/upload",
        "/api/gallery/upload",
        "/api/projects/upload",
        "/api/slides/upload",
        "/api/user/avatar",
    ] {
        let v = upload(a, path, "901", file(png.get_ref(), "png", "image/png"), 200).await;
        if path == "/api/gallery/upload" {
            assert_eq!(v["image"]["width"], 3);
            assert_eq!(v["image"]["height"], 4);
            let url = format!("/api/gallery/{}", v["image"]["id"]);
            guest.request("DELETE", &url, Value::Null, 401).await;
            a.request("DELETE", &url, Value::Null, 200).await;
            a.request("DELETE", &url, Value::Null, 404).await;
        } else {
            assert!(
                v["url"]
                    .as_str()
                    .unwrap()
                    .starts_with("https://raw.githubusercontent.com/fixture/media/")
            )
        }
        if path == "/api/posts/image" {
            let url = format!("/api/posts/image?id={}", v["id"]);
            guest.request("DELETE", &url, Value::Null, 401).await;
            a.request("DELETE", &url, Value::Null, 200).await;
            a.request("DELETE", &url, Value::Null, 404).await;
        }
    }
    assert_eq!(
        upload(
            a,
            "/api/upload-md",
            "901",
            file(b"# note", "md", "text/markdown"),
            200
        )
        .await["size"],
        6
    );
    assert_eq!(
        upload(
            a,
            "/api/admin/shop/cursors/upload",
            "901",
            file(gif.get_ref(), "gif", "image/gif"),
            200
        )
        .await["filename"],
        "qa-fixture.gif"
    );
}
async fn learning_actions(a: &Client, b: &Client, id: &str, mut save: Value) {
    let path = "/api/admin/notes/learn";
    let insights = "/api/admin/notes/insights";
    let other = "7c00dd91-278e-41f2-a56f-fbc85763777a";
    save["id"] = json!(other);
    save["draft"]["quiz"] = json!([{"question":"问题","answer":"答案"}]);
    save["draft"]["title"] = json!("关联笔记");
    a.post("/api/admin/notes", save, 200).await;
    let link = json!({"type":"link","owner":901,"id":id,"other":other,"enabled":true});
    b.post(path, link.clone(), 401).await;
    a.post(path, link, 200).await;
    assert_eq!(
        b.request("GET", &format!("{path}?type=graph"), Value::Null, 200)
            .await,
        "[]"
    );
    assert!(
        a.request(
            "GET",
            &format!("{path}?type=links&id={id}"),
            Value::Null,
            200
        )
        .await
        .contains(other)
    );
    a.post(path,json!({"type":"settings","id":null,"owner":901,"settings":{"goal":10,"newLimit":5,"focus":"","weakFirst":true}}),200).await;
    let deck: Value = serde_json::from_str(
        &a.request("GET", &format!("{path}?type=deck"), Value::Null, 200)
            .await,
    )
    .unwrap();
    let grade = json!({"type":"grade","id":other,"owner":901,"grade":"hard","key":deck["cards"][0]["key"],"attempts":0});
    a.post(path, grade.clone(), 200).await;
    a.post(path, grade, 409).await;
    let step = json!({"type":"step","id":other,"owner":901,"revision":1,"done":true});
    a.post(insights, step, 200).await;
    let overview = a
        .post(insights, json!({"type":"generate","owner":901}), 200)
        .await;
    assert_eq!(overview["completed"], 1);
    assert!(overview["generated"].is_string());
    assert_eq!(
        a.post(insights, json!({"type":"read","owner":901}), 200)
            .await["generated"],
        overview["generated"]
    );
    let mut ask = json!({"type":"ask","range":"linked","id":id,"owner":901,"question":"attack"});
    let out = a.post(path, ask.clone(), 200).await;
    assert!(out["sources"][0]["id"].is_string());
    let thread = out["id"].as_str().unwrap();
    let url = format!("{path}?type=thread&id={thread}");
    b.request("GET", &url, Value::Null, 404).await;
    ask["thread"] = json!(thread);
    ask["turns"] = json!(1);
    a.post(path, ask.clone(), 200).await;
    a.post(path, ask, 409).await;
    assert!(
        a.request(
            "GET",
            &format!("{path}?type=threads&q=attack"),
            Value::Null,
            200
        )
        .await
        .contains(thread)
    );
    a.post(
        path,
        json!({"type":"removeThread","id":thread,"owner":901,"turns":2}),
        200,
    )
    .await;
    a.request("GET", &url, Value::Null, 404).await;
    assert_eq!(
        a.post(path, json!({"type":"quiz","id":other,"owner":901}), 200)
            .await["quiz"][0]["answer"],
        "答案"
    );
    a.post(
        "/api/admin/notes/format",
        json!({"owner":901,"text":"题目？\n答案：好"}),
        200,
    )
    .await;
    a.post(
        "/api/admin/questions/format",
        json!({"q":"题目","a":"答案"}),
        200,
    )
    .await;
    a.post("/api/admin/study-plan/ai",json!({"date":"2026-12-20","instruction":"这天学什么","snapshot":{"startDate":"2026-12-20","weekdayMinutes":90,"weekendMinutes":150,"sundayRest":false,"days":{}}}),200).await;
}
async fn backup_actions(a: &Client, b: &Client) {
    let path = "/api/admin/notes/recovery";
    let manifest = a
        .post(path, json!({"owner":901,"type":"export"}), 200)
        .await;
    let transfer = &manifest["transfer"];
    let mut data = String::new();
    for i in 0..manifest["parts"].as_u64().unwrap() {
        let r = json!({"owner":901,"type":"read","transfer":transfer,"index":i});
        b.post(
            path,
            json!({"owner":902,"type":"read","transfer":transfer,"index":i}),
            409,
        )
        .await;
        data.push_str(a.post(path, r, 200).await["chunk"].as_str().unwrap())
    }
    a.post(
        path,
        json!({"owner":901,"type":"release","transfer":transfer}),
        200,
    )
    .await;
    let upload = "583271f3-486a-4759-af6d-252edc5ba9aa";
    let parts = [
        data.chars().take(55).collect::<String>(),
        data.chars().skip(55).collect::<String>(),
    ];
    for (i, chunk) in parts.iter().enumerate() {
        a.post(
            path,
            json!({"owner":901,"transfer":upload,"type":"write","index":i,"chunk":chunk}),
            200,
        )
        .await;
    }
    let mut restore = json!({"owner":901,"type":"replace","parts":2,"transfer":upload,"hash":manifest["hash"],"previous":"0".repeat(64)});
    a.post(path, restore.clone(), 409).await;
    restore["previous"] = manifest["hash"].clone();
    assert_eq!(a.post(path, restore.clone(), 200).await["notes"], 2);
    a.post(path, restore, 400).await;
}
