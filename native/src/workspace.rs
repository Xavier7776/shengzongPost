use crate::{session::Auth, *};
mod device;
use axum::{Extension, body::Body, http::HeaderMap};

pub fn routes() -> Router<PgPool> {
    Router::new()
        .route("/api/admin/study-records", get(handle).post(handle))
        .route("/api/admin/study-sync", get(handle).post(handle))
        .route("/api/study-sync", axum::routing::post(device::sync))
        .route("/api/admin/study-plan", get(handle).put(handle))
        .route("/api/research/workbook", get(handle).put(handle))
}
pub async fn body(raw: Body, limit: usize) -> Result<Value> {
    let bytes = axum::body::to_bytes(raw, limit)
        .await
        .map_err(|_| Failure(StatusCode::PAYLOAD_TOO_LARGE, "请求体过大"))?;
    serde_json::from_slice(&bytes).map_err(|_| Failure(StatusCode::BAD_REQUEST, "无效 JSON"))
}
pub(crate) fn reply(v: Value) -> Result<Response> {
    let status = v["status"]
        .as_u64()
        .and_then(|n| u16::try_from(n).ok())
        .and_then(|n| StatusCode::from_u16(n).ok())
        .ok_or_else(missing)?;
    let mut response = (
        status,
        [(header::CACHE_CONTROL, "private, no-store")],
        Json(&v["body"]),
    )
        .into_response();
    if let Some(retry) = v["retry"].as_u64() {
        response
            .headers_mut()
            .insert(header::RETRY_AFTER, HeaderValue::from(retry));
    }
    Ok(response)
}
async fn handle(
    Extension(auth): Extension<Auth>,
    peer: Option<Extension<axum::extract::ConnectInfo<std::net::SocketAddr>>>,
    uri: axum::http::Uri,
    method: axum::http::Method,
    h: HeaderMap,
    raw: Body,
) -> Result<Response> {
    let c = auth.config()?;
    let write = matches!(method, axum::http::Method::PUT | axum::http::Method::POST);
    if write {
        c.guard(&h)?
    }
    let (op, limit) = match (uri.path(), write) {
        ("/api/admin/study-sync", true) => ("study.device.write", 1024),
        ("/api/admin/study-sync", false) => ("study.device.get", 0),
        ("/api/admin/study-plan", true) => ("study.plan.save", 512 * 1024),
        ("/api/admin/study-plan", false) => ("study.plan.get", 0),
        ("/api/admin/study-records", true) => ("study.records.write", 4 * 1024 * 1024),
        ("/api/admin/study-records", false) => ("study.records.get", 0),
        ("/api/research/workbook", true) => ("workbook.save", 4 * 1024 * 1024),
        ("/api/research/workbook", false) => ("workbook.get", 0),
        _ => return Err(missing()),
    };
    let user = match c.actor(&h).await {
        Ok(a) if a.admin || op.starts_with("workbook.") => a,
        Ok(_) | Err(Failure(StatusCode::UNAUTHORIZED, _)) => {
            return reply(run("api.begin", &json!({"op":op}))?);
        }
        Err(e) => return Err(e),
    };
    if h.get("x-account-id")
        .is_some_and(|v| v != user.id.to_string().as_str())
    {
        return Err(session::denied());
    }
    if write
        && h.get("x-study-owner")
            .is_some_and(|v| v != user.id.to_string().as_str())
    {
        return Err(session::denied());
    }
    let mut input = json!({"op":op,"actor":user.id});
    let grade = |record_id: String| async move {
        let graded = match peer {
            Some(Extension(axum::extract::ConnectInfo(addr))) => {
                study::grade(c, user.id, addr, &record_id)
                    .await
                    .unwrap_or(false)
            }
            None => false,
        };
        reply(json!({"status":200,"body":{"graded":graded}}))
    };
    let mut answer = false;
    if write {
        let mut payload = body(raw, limit).await?;
        if op == "study.records.write"
            && payload["type"] == "create"
            && field(&payload["entry"], "id").starts_with("web:early_")
        {
            let now = chrono::Utc::now();
            let day = (now + chrono::Duration::hours(8)).date_naive();
            if field(&payload["entry"], "date") != day.to_string() {
                return reply(
                    json!({"status":409,"body":{"error":"日期已变化，请刷新后再记录。"}}),
                );
            }
            payload["entry"]["recordedAt"] = now.timestamp_millis().into();
        }
        if op == "study.records.write" && payload["type"] == "regrade" {
            return grade(field(&payload, "id").to_owned()).await;
        }
        answer = op == "study.records.write" && payload["type"] == "answer";
        input["body"] = if answer {
            match study::submit_answer(&c.db, user.id, &payload).await {
                Ok(entry) => entry,
                Err(Failure(status, message)) => {
                    return reply(json!({"status":status.as_u16(),"body":{"error":message}}));
                }
            }
        } else {
            payload
        };
    }
    let plan = run("api.begin", &input)?;
    if plan["status"].is_number() {
        return reply(plan);
    }
    let call = &plan["calls"][0];
    let args = &call[1];
    let db = &c.db;
    let id = user.id;
    if args[0] != id {
        return Err(missing());
    }
    let rev = |i: usize| {
        args[i]
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .ok_or_else(missing)
    };
    let result=match call[0].as_str().unwrap_or_default(){
        "studyDevice"=>device::current(db,id).await?,
        "createStudyPairing"=>device::pair(db,id).await?,
        "revokeStudyDevice"=>{sqlx::query("DELETE FROM study_sync_devices WHERE user_id=$1").bind(id).execute(db).await?;Value::Null}
        "listStudyRecords"=>records(db,id).await?,
        "loadStudyPlan"=>load(db,id).await?,
        "getResearchWorkbook"=>sqlx::query_scalar::<_,Value>("SELECT jsonb_build_object('snapshot',snapshot,'revision',revision,'updated_at',updated_at) FROM research_workbooks WHERE user_id=$1").bind(id).fetch_optional(db).await?.unwrap_or_default(),
        "saveStudyPlan"=>save(db,id,&args[1],rev(2)?,false).await?,
        "saveResearchWorkbook"=>save(db,id,&input["body"]["snapshot"],rev(2)?,true).await?,
        "insertStudyRecords"=>insert(db,id,&args[1],args[2]==true).await?,
        "updateStudyRecord"=>{
            let n=sqlx::query(r#"UPDATE study_records SET study_date=(($4::jsonb)->>'date')::date,title=$4->>'title',track=$4->>'track',minutes=($4->>'minutes')::int,outcome=$4->>'outcome',note=$4->>'note',review=($4->>'review')::bool,revision=revision+1
              WHERE user_id=$1 AND id=$2 AND revision=$3 AND NOT sync_removed"#)
                .bind(id).bind(args[1].as_str()).bind(rev(2)?).bind(&args[3]).execute(db).await?.rows_affected();
            json!(n==1)
        }
        "deleteStudyRecord"=>{
            let key=args[1].as_str().ok_or_else(missing)?;
            let sql=if key.starts_with("android:"){
                "UPDATE study_records SET sync_removed=TRUE,study_date=DATE '1000-01-01',title='已删除',track='other',minutes=1,outcome='again',note='',review=FALSE,recorded_at=0,revision=revision+1 WHERE user_id=$1 AND id=$2 AND revision=$3 AND NOT sync_removed"
            }else{"DELETE FROM study_records WHERE user_id=$1 AND id=$2 AND revision=$3"};
            json!(sqlx::query(sql).bind(id).bind(key).bind(rev(2)?).execute(db).await?.rows_affected()==1)
        }
        _=>return Err(missing())
    };
    if answer {
        let Some(record_id) = result[0].as_str() else {
            return reply(json!({"status":409,"body":{"error":"记录已存在，请重新读取计划。"}}));
        };
        return grade(record_id.to_owned()).await;
    }
    if let Some(key) = plan["wrap"].as_str() {
        return reply(json!({"status":200,"body":{(key):result}}));
    }
    reply(run(
        "api.finish",
        &json!({"op":op,"context":plan["context"],"values":[result]}),
    )?)
}
pub(crate) fn forecast_titles() -> Vec<&'static str> {
    rows(&study::COURSE["catalog"])
        .iter()
        .filter(|u| !field(u, "id").ends_with("-recall"))
        .map(|u| field(u, "title"))
        .collect()
}
pub async fn records(db: &PgPool, id: i32) -> Result<Value> {
    Ok(Value::Array(sqlx::query_scalar(concat!(include_str!("../sql/actual-study-days.sql"),"SELECT jsonb_build_object('id',id,'date',actual_date,'plannedDate',NULLIF(study_date,actual_date),'title',title,'track',track,'minutes',minutes,'outcome',outcome,'note',note,'review',review,'recordedAt',recorded_at,'revision',revision)
        FROM dated ORDER BY actual_date DESC,recorded_at DESC,id DESC"))
        .bind(id).bind(forecast_titles()).fetch_all(db).await?))
}
pub async fn load(db: &PgPool, id: i32) -> Result<Value> {
    let Some((v, rev)) = sqlx::query_as::<_, (Value, i32)>(
        "SELECT snapshot,revision FROM study_plans WHERE user_id=$1",
    )
    .bind(id)
    .fetch_optional(db)
    .await?
    else {
        return Ok(Value::Null);
    };
    let plan = run("study.plan", &v)?;
    if plan.is_null() {
        return Err(Failure(StatusCode::INTERNAL_SERVER_ERROR, "计划数据无效"));
    }
    Ok(json!({"snapshot":plan,"revision":rev}))
}
async fn save(db: &PgPool, id: i32, snapshot: &Value, rev: i32, workbook: bool) -> Result<Value> {
    let table = if workbook {
        "research_workbooks"
    } else {
        "study_plans"
    };
    let result = if workbook {
        "jsonb_build_object('revision',revision,'updated_at',updated_at)"
    } else {
        "jsonb_build_object('snapshot',snapshot,'revision',revision)"
    };
    let sql = if rev == 0 {
        format!(
            "INSERT INTO {table}(user_id,snapshot) VALUES($1,$2) ON CONFLICT(user_id) DO NOTHING RETURNING {result}"
        )
    } else {
        format!(
            "UPDATE {table} SET snapshot=$2,revision=revision+1,updated_at=now() WHERE user_id=$1 AND revision=$3 RETURNING {result}"
        )
    };
    let mut q = sqlx::query_scalar(&sql).bind(id).bind(snapshot);
    if rev > 0 {
        q = q.bind(rev)
    }
    Ok(q.fetch_optional(db).await?.unwrap_or_default())
}
async fn insert(
    db: impl sqlx::PgExecutor<'_>,
    id: i32,
    entries: &Value,
    restore: bool,
) -> Result<Value> {
    // Last occurrence wins within the batch. Only explicit imports restore mobile tombstones.
    let inserted=sqlx::query_scalar::<_,String>(r#"INSERT INTO study_records(user_id,id,study_date,title,track,minutes,outcome,note,review,recorded_at)
        SELECT DISTINCT ON (e->>'id') $1,e->>'id',(e->>'date')::date,e->>'title',e->>'track',(e->>'minutes')::int,e->>'outcome',e->>'note',(e->>'review')::boolean,(e->>'recordedAt')::bigint
        FROM jsonb_array_elements($2) WITH ORDINALITY AS entries(e,n) ORDER BY e->>'id',n DESC
        ON CONFLICT(user_id,id) DO UPDATE SET study_date=EXCLUDED.study_date,title=EXCLUDED.title,track=EXCLUDED.track,minutes=EXCLUDED.minutes,outcome=EXCLUDED.outcome,note=EXCLUDED.note,review=EXCLUDED.review,recorded_at=EXCLUDED.recorded_at,sync_removed=false,revision=study_records.revision+1
        WHERE $3 AND study_records.sync_removed RETURNING id"#)
        .bind(id).bind(entries).bind(restore).fetch_all(db).await?;
    Ok(json!(inserted))
}
