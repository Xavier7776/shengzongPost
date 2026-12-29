//! Explicit maintenance commands. Never run as part of HTTP service startup.
use crate::{admin, data, field, rows, run, study};
use chrono::Utc;
use serde_json::{Value, json};
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::{env, fs, path::Path, time::Duration};
type Job<T> = Result<T, Box<dyn std::error::Error>>;
mod backup;
mod crawl;
mod cursors;
mod nightly;
mod search;
fn setting(name: &str) -> Option<String> {
    env::var(name).ok().filter(|s| !s.is_empty()).or_else(|| {
        let path = [".env.local", "../.env.local"]
            .into_iter()
            .find(|p| Path::new(p).is_file())?;
        dotenvy::from_path_iter(path)
            .ok()?
            .flatten()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v)
    })
}
async fn pool() -> Job<PgPool> {
    let url = setting("DATABASE_URL")
        .or_else(|| setting("MINDSTACK_ACCOUNT_DATABASE_URL"))
        .ok_or("DATABASE_URL")?;
    Ok(PgPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await?)
}
fn today() -> chrono::NaiveDate {
    (Utc::now() + chrono::Duration::hours(8)).date_naive()
}
fn preflight(path: &str) -> Value {
    match fs::read(path) {
        Ok(raw) => match serde_json::from_slice(&raw) {
            Ok(v) => admin::publication::preflight(&v, &today().to_string()),
            Err(_) => json!({"ok":false,"errors":["invalid JSON"]}),
        },
        Err(_) => json!({"ok":false,"errors":["unable to read or validate candidate file"]}),
    }
}
const HELP: &str = "mindstack-site [command]
  learn:validate FILE
  study:nightly [KEY_FILE]
  crawl:skills | crawl:trending
  cursor:fetch | cursor:sprites | cursor:posters [--key KEY [--insert] | --dump KEY | --all]
  db:apply FILE | db:backup | db:check | db:verify FILE | db:restore FILE HOST
  search:replay SNAPSHOT REPORT [JUDGMENTS] [QUERY.sql] | search:metrics FILE";
pub(crate) async fn cli(a: &[String]) -> Result<(), &'static str> {
    let cmd = a[0].as_str();
    let args = &a[1..];
    let result = match (cmd, args) {
        ("--help" | "-h", []) => {
            println!("{HELP}");
            return Ok(());
        }
        ("learn:validate", _) => {
            let v = match args {
                [file] => preflight(file),
                _ => {
                    json!({"ok":false,"errors":["usage: npm run learn:validate -- <candidate.json>"]})
                }
            };
            println!("{v}");
            return if v["ok"] == true {
                Ok(())
            } else {
                std::process::exit(1)
            };
        }
        ("study:nightly", [] | [_]) => nightly::generate(args.first()).await,
        ("db:apply", [file]) => migrate(file).await,
        ("search:replay", [_, _] | [_, _, _] | [_, _, _, _]) => search::replay(args).await,
        ("search:metrics", [file]) => search::metrics(file),
        ("crawl:skills" | "crawl:trending", []) => crawl::execute(cmd).await,
        ("cursor:fetch" | "cursor:sprites" | "cursor:posters", _) => {
            cursors::execute(cmd, args).await
        }
        ("db:backup" | "db:verify" | "db:restore" | "db:check", _) => backup::execute(cmd, args),
        _ => return Err(HELP),
    };
    // Tool errors may include database credentials, file names, or private records.
    match result {
        Ok(v) => {
            println!("{v}");
            Ok(())
        }
        Err(e) => {
            let safe = [
                "晚间复盘需要唯一的管理员账号。",
                "找不到 OpenCode Go 密钥。",
                "DeepSeek 返回的复盘格式无效。",
                "未生成复盘",
                "备份失败，原有备份未覆盖",
                "备份工具执行失败",
                "需要有效的 RSA 3072 位或更长的恢复证书",
                "缺少备份工具或数据库配置",
                "必须使用 Neon 直连地址",
                "仅允许已核实主机上的 m11_backup_restore",
                "Set a local MINDSTACK_REPLAY_DATABASE_URL",
                "Local replay only",
                "Snapshot or judgments mismatch",
                "Snapshot count mismatch",
                "Duplicate page result",
                "Incorrect totals",
                "Incorrect facet",
                "Unstable ordering",
                "GitHub 请求失败",
            ];
            let msg = e.to_string();
            Err(safe
                .into_iter()
                .find(|s| *s == msg)
                .unwrap_or("任务失败，请检查配置、输入文件及服务状态"))
        }
    }
}
async fn migrate(path: &str) -> Job<Value> {
    let sql = fs::read_to_string(path)?;
    if sql.trim().is_empty() {
        return Err("SQL 文件为空".into());
    }
    let db = pool().await?;
    // PostgreSQL parses the entire script, including dollar-quoted function bodies.
    sqlx::raw_sql(sql.trim_start_matches('\u{feff}'))
        .execute(&db)
        .await?;
    Ok(json!({"status":"applied","file":path}))
}

#[cfg(test)]
async fn fixtures(tables: &[&str]) -> Job<PgPool> {
    let db = PgPoolOptions::new()
        .max_connections(1)
        .connect(&env::var("MINDSTACK_TEST_DATABASE_URL")?)
        .await?;
    for table in tables {
        // Do not consume the original serial sequences.
        sqlx::raw_sql(&format!("CREATE TEMP TABLE {table} (LIKE public.{table} INCLUDING ALL); CREATE TEMP SEQUENCE {table}_fixture; ALTER TABLE {table} ALTER COLUMN id SET DEFAULT nextval('{table}_fixture')")).execute(&db).await?;
    }
    Ok(db)
}
