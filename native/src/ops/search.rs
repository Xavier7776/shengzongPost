use super::*;
use sha2::{Digest, Sha256};
use sqlx::Connection;
use std::{
    collections::{HashMap, HashSet},
    io::Write,
};

fn latency(samples: &Value) -> Job<Value> {
    let mut a = samples
        .as_array()
        .ok_or("Invalid latency")?
        .iter()
        .map(|n| {
            n.as_f64()
                .filter(|x| x.is_finite() && *x >= 0.)
                .ok_or("Invalid latency")
        })
        .collect::<Result<Vec<_>, _>>()?;
    a.sort_by(f64::total_cmp);
    let p = |n: usize| {
        a.get((n * a.len()).div_ceil(100).saturating_sub(1))
            .copied()
    };
    Ok(json!({"samples":a.len(),"p50":p(50),"p95":p(95),"p99":p(99)}))
}
fn key(v: &Value) -> String {
    format!(
        "{}:{}",
        field(v, "type"),
        v["id"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| v["id"].to_string())
    )
}
fn relevance(j: &Value, res: &Value) -> Job<Value> {
    let mut grades = HashMap::new();
    for x in j["relevant"]
        .as_array()
        .ok_or("Invalid relevance judgments")?
    {
        let grade = x["grade"]
            .as_u64()
            .filter(|g| (1..=3).contains(g))
            .ok_or("Invalid grade")?;
        if grades
            .insert(x["key"].as_str().ok_or("Invalid key")?, grade)
            .is_some()
        {
            return Err("Duplicate judgment".into());
        }
    }
    let mut seen = HashSet::new();
    let mut actual = vec![];
    for item in res["results"].as_array().ok_or("Invalid search response")? {
        let k = key(item);
        actual.push(*grades.get(k.as_str()).unwrap_or(&0));
        if !seen.insert(k) {
            return Err("Duplicate search result".into());
        }
    }
    if grades.is_empty() {
        return Ok(json!({"recall20":null,"mrr10":null,"ndcg10":null}));
    }
    let mut ideal = grades.values().copied().collect::<Vec<_>>();
    ideal.sort_by(|a, b| b.cmp(a));
    let dcg = |a: &[u64]| {
        a.iter()
            .take(10)
            .enumerate()
            .map(|(i, g)| ((1u32 << *g) - 1) as f64 / ((i + 2) as f64).log2())
            .sum::<f64>()
    };
    Ok(
        json!({"recall20":actual.iter().take(20).filter(|&&g|g>0).count() as f64/grades.len() as f64,
 "mrr10":actual.iter().take(10).position(|&g|g>0).map_or(0.,|i|1./(i+1) as f64),"ndcg10":dcg(&actual)/dcg(&ideal)}),
    )
}
pub(super) fn metrics(file: &str) -> Job<Value> {
    let v: Value = serde_json::from_slice(&fs::read(file)?)?;
    let mut out = relevance(&v["judgment"], &v["response"])?;
    if let Some(a) = v.get("samples") {
        out["latency"] = latency(a)?
    }
    Ok(out)
}
async fn seed(c: &mut sqlx::PgConnection, s: &Value) -> Job<()> {
    // Only this connection sees the fixtures. Never clear or read application tables.
    sqlx::raw_sql("SET search_path=pg_temp; SET statement_timeout='15s';
 CREATE TEMP TABLE users(id int,name text);
 CREATE TEMP TABLE posts(slug text,title text,excerpt text,cover_image text,tags text[],author_id int,created_at timestamptz,content text,published boolean);
 CREATE TEMP TABLE skills(slug text,name text,chinese_summary text,description text,cover_image text,tags text[],category text,created_at timestamptz,content text);
 CREATE TEMP TABLE gallery_images(id int,title text,description text,category text,url text,tags text[],created_at timestamptz);").execute(&mut *c).await?;
    for (k, t) in [
        ("posts", "posts"),
        ("skills", "skills"),
        ("gallery", "gallery_images"),
    ] {
        let sql = format!("INSERT INTO {t} SELECT * FROM jsonb_populate_recordset(null::{t},$1)");
        sqlx::query(&sql).bind(&s[k]).execute(&mut *c).await?;
    }
    sqlx::raw_sql("UPDATE posts SET published=true;BEGIN READ ONLY")
        .execute(c)
        .await?;
    Ok(())
}
async fn query(
    c: &mut sqlx::PgConnection,
    q: &str,
    kind: &str,
    page: u64,
    sql: &str,
) -> Job<Value> {
    let mut v = json!({"q":q,"type":kind});
    if page > 0 {
        v["page"] = json!(page.to_string());
        v["pageSize"] = json!("50")
    }
    Ok(data::search_on(c, &v, sql).await.map_err(|e| e.1)?)
}
async fn check(c: &mut sqlx::PgConnection, j: &Value, sql: &str) -> Job<Value> {
    let q = field(j, "q");
    let first = query(c, q, "all", 0, sql).await?;
    if first != query(c, q, "all", 0, sql).await? {
        return Err("Unstable ordering".into());
    }
    let mut all = HashSet::new();
    let mut counts = json!({"all":0,"post":0,"skill":0,"gallery":0});
    for page in 1.. {
        let v = query(c, q, "all", page, sql).await?;
        for x in rows(&v["results"]) {
            if !all.insert(key(x)) {
                return Err("Duplicate page result".into());
            }
            let k = field(x, "type");
            counts[k] = json!(counts[k].as_u64().ok_or("Invalid facet")? + 1);
        }
        if page >= v["totalPages"].as_u64().ok_or("Missing page count")? {
            break;
        }
    }
    counts["all"] = json!(all.len());
    if first["counts"] != counts
        || first["total"] != counts["all"]
        || j["category"] == "zero" && !all.is_empty()
    {
        return Err("Incorrect totals".into());
    }
    for kind in ["post", "skill", "gallery"] {
        let v = query(c, q, kind, 0, sql).await?;
        if v["total"] != counts[kind]
            || v["counts"] != counts
            || rows(&v["results"]).iter().any(|r| r["type"] != kind)
        {
            return Err("Incorrect facet".into());
        }
    }
    let mut v = relevance(j, &first)?;
    v["id"] = j["id"].clone();
    v["q"] = json!(q);
    v["counts"] = counts;
    v["top3"] = json!(
        rows(&first["results"])
            .iter()
            .take(3)
            .map(key)
            .collect::<Vec<_>>()
    );
    Ok(v)
}
pub(super) async fn replay(args: &[String]) -> Job<Value> {
    let raw = fs::read(&args[0])?;
    let s: Value = serde_json::from_slice(&raw)?;
    let (judgments, query_file) = match &args[2..] {
        [file] if file.ends_with(".sql") => (None, Some(file)),
        [file] => (Some(file), None),
        [file, source] => (Some(file), Some(source)),
        _ => (None, None),
    };
    let suite = if let Some(file) = judgments {
        fs::read(file)?
    } else {
        include_bytes!("../../../__tests__/fixtures/search-relevance-queries.json").to_vec()
    };
    let j: Value = serde_json::from_slice(&suite)?;
    let queries = rows(&j["queries"]);
    if s["snapshot_at"] != j["snapshotAt"]
        || queries
            .iter()
            .filter(|q| !rows(&q["relevant"]).is_empty())
            .count()
            < 30
    {
        return Err("Snapshot or judgments mismatch".into());
    }
    for (table, kind) in [
        ("posts", "post"),
        ("gallery", "gallery"),
        ("skills", "skill"),
    ] {
        if j["counts"][kind] != s[table].as_array().ok_or("Missing snapshot rows")?.len() {
            return Err("Snapshot count mismatch".into());
        }
    }
    let dsn = env::var("MINDSTACK_REPLAY_DATABASE_URL")
        .map_err(|_| "Set a local MINDSTACK_REPLAY_DATABASE_URL")?;
    let url = url::Url::parse(&dsn)?;
    if !matches!(url.host_str(), Some("127.0.0.1" | "[::1]" | "localhost"))
        || url.query_pairs().any(|(k, _)| k != "sslmode")
    {
        return Err("Local replay only".into());
    }
    let mut c = sqlx::PgConnection::connect(&dsn).await?;
    seed(&mut c, &s).await?;
    // Accept a trusted local baseline with the same seven bind parameters.
    let baseline = query_file.map(fs::read_to_string).transpose()?;
    let sql = baseline.as_deref().unwrap_or(data::SEARCH_SQL);
    if !matches!(
        sql.split_whitespace()
            .next()
            .map(str::to_ascii_uppercase)
            .as_deref(),
        Some("WITH" | "SELECT")
    ) {
        return Err("Expected search query".into());
    }
    let mut results = vec![];
    let mut times = vec![];
    for q in queries {
        let start = std::time::Instant::now();
        results.push(check(&mut c, q, sql).await?);
        times.push(start.elapsed().as_secs_f64() * 1000.);
    }
    c.close().await?;
    let mean = |k: &str| {
        let a = results
            .iter()
            .filter_map(|r| r[k].as_f64())
            .collect::<Vec<_>>();
        a.iter().sum::<f64>() / a.len() as f64
    };
    let digest = |v: &[u8]| format!("{:x}", Sha256::digest(v));
    let parsed = run("search.parse", &json!({"q":queries[0]["q"]})).map_err(|e| e.1)?;
    let plan = run("search.plan", &parsed).map_err(|e| e.1)?;
    let summary = json!({"queries":queries.len(),"recall20":mean("recall20"),"mrr10":mean("mrr10"),"ndcg10":mean("ndcg10"),"facetAccuracy":1});
    let mut report = summary.clone();
    let details = json!({"snapshotAt":s["snapshot_at"],"snapshotSha256":digest(&raw),"judgmentsSha256":digest(&suite),"sourceSha256":digest(sql.as_bytes()),"judgedQueries":results.iter().filter(|r|!r["recall20"].is_null()).count(),"zeroResultRate":results.iter().filter(|r|r["counts"]["all"]==0).count() as f64/results.len() as f64,"errorRate":0,"rows":results,"statement":{"query":sql,"params":[parsed["q"],plan["term"],plan["prefix"],parsed["sort"],parsed["type"],parsed["pageSize"],plan["offset"]]},"querySuiteLatencyMs":latency(&json!(times))?});
    report
        .as_object_mut()
        .unwrap()
        .extend(details.as_object().unwrap().clone());
    fs::File::create_new(&args[1])?.write_all(&serde_json::to_vec_pretty(&report)?)?;
    Ok(summary)
}
#[test]
fn ranking() {
    let q = json!({"relevant":[{"key":"post:a","grade":3}]});
    let r = json!({"results":[{"type":"skill","id":"x"},{"type":"post","id":"a"}]});
    let a = relevance(&q, &r).unwrap();
    assert_eq!(a["mrr10"], 0.5);
    assert_eq!(a["recall20"], 1.0);
    assert_eq!(latency(&json!([4, 1, 3, 2])).unwrap()["p50"], 2.0);
    assert!(relevance(&q, &json!({"results":[{},{}]})).is_err());
}
