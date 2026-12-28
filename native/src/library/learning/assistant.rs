use super::*;
use std::collections::BTreeSet;
use unicode_normalization::UnicodeNormalization;

fn terms(text: &str) -> BTreeSet<String> {
    let mut terms = BTreeSet::new();
    let mut word = String::new();
    let mut prior = None;
    let common = "ai 提炼 补充 待核对 笔记 原文 识别 示例 代码 使用 什么 为什么 如何 可以 需要 通过 一个 以及 进行 问题 知识点 核心 概念 注意 分析 函数 下面 方法";
    for c in text.nfkc().flat_map(char::to_lowercase).chain([' ']) {
        if c.is_ascii_alphanumeric() {
            word.push(c)
        } else {
            if word.len() > 1 && word != "ai" && word.bytes().any(|b| b.is_ascii_alphabetic()) {
                terms.insert(std::mem::take(&mut word));
            }
            word.clear()
        }
        if ('\u{3400}'..='\u{9fff}').contains(&c) {
            if let Some(p) = prior {
                let pair = format!("{p}{c}");
                if !common.contains(&pair) {
                    terms.insert(pair);
                }
            }
            prior = Some(c)
        } else {
            prior = None
        }
    }
    terms
}
pub(super) fn connections(notes: &[Value], id: &str) -> Result<Value> {
    let mut linked = vec![];
    let mut scored = vec![];
    let focus = notes.iter().find(|n| n["id"] == id).ok_or_else(missing)?;
    let words = |n: &Value| {
        terms(&format!(
            "{} {}",
            field(n, "title"),
            short(field(n, "text"), 12000)
        ))
    };
    let title = terms(field(focus, "title"));
    let main = words(focus);
    for n in notes.iter().filter(|n| n["id"] != id) {
        let mut row = json!({"id":n["id"],"title":n["title"]});
        if n["linked"] == true {
            row["reason"] = if n["folder"] == "" {
                json!("未分类")
            } else {
                n["folder"].clone()
            };
            linked.push(row);
            continue;
        }
        let search = words(n);
        let heading = terms(field(n, "title"));
        let mut both: Vec<_> = main
            .intersection(&search)
            .map(|w| {
                (
                    1 + usize::from(title.contains(w)) + usize::from(heading.contains(w)),
                    w.as_str(),
                )
            })
            .collect();
        both.sort_by_key(|x| std::cmp::Reverse(x.0));
        if both.is_empty() || both.len() == 1 && both[0].0 == 1 {
            continue;
        }
        let score =
            both.iter().map(|x| x.0).sum::<usize>() as f64 / ((search.len() + 5) as f64).sqrt();
        row["reason"] = json!(format!(
            "共同概念 · {}",
            both.iter()
                .take(3)
                .map(|x| x.1)
                .collect::<Vec<_>>()
                .join("、")
        ));
        scored.push((score, row))
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(
        json!({"linked":linked,"related":scored.into_iter().take(5).map(|x|x.1).collect::<Vec<_>>()}),
    )
}
fn retrieve(notes: &[Value], b: &Value, previous: &Value) -> Vec<Value> {
    let query = terms(field(b, "question"));
    let prior = terms(field(previous, "question"));
    let mut chunks = vec![];
    for n in notes {
        let title = terms(field(n, "title"));
        let current = n["id"] == b["id"];
        let base = if current {
            10
        } else if b["range"] == "linked" {
            5
        } else {
            0
        };
        let chars: Vec<_> = field(n, "text").chars().collect();
        for start in (0..chars.len()).step_by(1050) {
            let text: String = chars[start..].iter().take(1200).collect();
            let set = terms(&text);
            let score = base
                + 30 * query.intersection(&title).count()
                + 20 * query.intersection(&set).count()
                + 8 * prior
                    .iter()
                    .filter(|w| set.contains(*w) || title.contains(*w))
                    .count();
            if score > 0 {
                chunks.push((score, json!({"id":n["id"],"title":n["title"],"text":text})))
            }
            if start + 1200 >= chars.len() {
                break;
            }
        }
    }
    chunks.sort_by_key(|x| std::cmp::Reverse(x.0));
    let mut count = HashMap::new();
    chunks
        .into_iter()
        .filter_map(|(_, n)| {
            let c = count.entry(field(&n, "id").to_owned()).or_insert(0);
            *c += 1;
            (*c <= if notes.len() > 1 { 3 } else { 8 }).then_some(n)
        })
        .take(8)
        .collect()
}
pub(super) fn index<'a>(list: &'a [Value], item: &Value) -> Option<&'a Value> {
    list.get(usize::try_from(item["index"].as_u64()?.checked_sub(1)?).ok()?)
}
pub(super) fn quoted(v: &Value, body: &str) -> bool {
    let q = field(v, "quote").trim();
    valid(q, 350) && q.chars().count() >= 2 && body.contains(q)
}
fn grounded(raw: &Value, list: &[Value]) -> Option<Value> {
    if !valid(field(raw, "answer"), 3200) {
        return None;
    }
    let mut refs = vec![];
    for s in rows(&raw["sources"]).iter().take(6) {
        let n = index(list, s)?;
        if !quoted(s, field(n, "text")) {
            return None;
        }
        refs.push(json!({"id":n["id"],"title":n["title"],"quote":field(s,"quote").trim()}))
    }
    (!refs.is_empty()).then(|| json!({"answer":raw["answer"],"sources":refs}))
}
async fn record(
    db: &PgPool,
    user: i32,
    b: &Value,
    anchor: Option<&str>,
    answer: Value,
) -> Result<Value> {
    let turns = if b["thread"].is_null() {
        0
    } else {
        number(b, "turns")?
    };
    let question = field(b, "question").trim();
    let mut msg:Value=sqlx::query_scalar("WITH started AS (
 INSERT INTO study_note_threads(user_id,id,scope,anchor,title)
 SELECT $1,gen_random_uuid(),$3,$4::text::uuid,left($5,100) WHERE $6::int=0 AND $2::text IS NULL ON CONFLICT DO NOTHING RETURNING id,turns
 ), advanced AS (
 UPDATE study_note_threads SET turns=turns+1,updated_at=now() WHERE user_id=$1 AND id=$2::text::uuid AND turns=$6 AND $6::int>0 AND scope=$3 AND anchor IS NOT DISTINCT FROM $4::text::uuid RETURNING id,turns)
 INSERT INTO study_note_messages(user_id,thread_id,seq,question,answer,sources)
 SELECT $1,id,turns,$5,$7,$8 FROM (SELECT * FROM started UNION ALL SELECT * FROM advanced) t
 RETURNING jsonb_build_object('id',thread_id,'seq',seq,'created',created_at,'question',question,'answer',answer,'sources',sources)")
.bind(user).bind(b["thread"].as_str()).bind(field(b,"range")).bind(anchor).bind(question).bind(turns).bind(field(&answer,"answer")).bind(&answer["sources"]).fetch_optional(db).await?.ok_or_else(conflict)?;
    let id = msg.as_object_mut().unwrap().remove("id");
    Ok(json!({"answer":answer["answer"],"sources":answer["sources"],"id":id,"message":msg}))
}
pub(super) async fn handle(
    db: &PgPool,
    user: i32,
    op: &str,
    b: &Value,
    ai: &provider::Model,
) -> Result<Value> {
    let id = b["id"].as_str();
    let anchor = if b["range"] == "all" { None } else { id };
    let mut notes = materials(
        db,
        user,
        id,
        op == "quiz" || op == "ask" && b["range"] == "one",
    )
    .await?;
    let mut context;
    let list;
    if op == "ask" {
        let mut previous = Value::Null;
        if let Some(t) = b["thread"].as_str() {
            let thread = conversation(db, user, t, i32::MAX)
                .await?
                .ok_or_else(conflict)?;
            if thread["turns"] != b["turns"]
                || thread["anchor"] != json!(anchor)
                || thread["scope"] != b["range"]
            {
                return Err(conflict());
            }
            let last = &thread["messages"][0];
            previous =
                json!({"question":last["question"],"answer":short(field(last,"answer"),1200)})
        }
        if b["range"] == "linked" {
            notes.retain(|n| n["linked"] == true || n["id"] == b["id"]);
            if notes.len() < 2 {
                return record(db,user,b,anchor,json!({"answer":"这篇笔记还没有双向关联。可以先在「关联」中添加笔记。","sources":[]})).await;
            }
        }
        list = retrieve(&notes, b, &previous);
        context = json!({"previous":previous,"question":field(b,"question").trim()})
    } else {
        let active = notes
            .iter()
            .find(|n| n["id"] == b["id"])
            .ok_or_else(missing)?;
        if active["text"] == "" {
            return Err(invalid());
        }
        context =
            json!({"focus":{"title":active["title"],"text":short(field(active,"text"),6000)}});
        if op == "quiz" {
            context["existing"] = json!(short(field(b, "existing"), 2000));
            list = vec![]
        } else {
            let ranked = connections(&notes, id.ok_or_else(invalid)?)?;
            notes.retain(|n| n["linked"] != true && n["id"] != b["id"] && n["text"] != "");
            notes.sort_by_key(|n| !rows(&ranked["related"]).iter().any(|r| r["id"] == n["id"]));
            list = notes
                .iter()
                .take(15)
                .map(|n| json!({"id":n["id"],"title":n["title"],"text":short(field(n,"text"),520)}))
                .collect()
        }
    }
    context["passages"]=Value::Array(list.iter().enumerate().map(|(i,n)|json!({"index":i+1,"title":n["title"],"text":n["text"],"current":n["id"]==b["id"]})).collect());
    let raw = if list.is_empty() && op != "quiz" {
        json!({"links":[]})
    } else {
        ai.ask(op, context.clone()).await?
    };
    match op{
"ask"=>record(db,user,b,anchor,grounded(&raw,&list).unwrap_or_else(||json!({"answer":"在所选笔记中没有找到足够依据。试试换一个关键词或扩大提问范围。","sources":[]}))).await,
"suggest"=>{let mut seen=BTreeSet::new();let suggestions:Vec<_>=raw["links"].as_array().ok_or_else(bad_ai)?.iter().filter_map(|x|{let n=index(&list,x)?;(valid(field(x,"reason"),180)&&seen.insert(field(n,"id"))).then(||json!({"id":n["id"],"title":n["title"],"reason":x["reason"]}))}).take(4).collect();Ok(json!({"links":suggestions}))},
_=>{let quiz:Vec<_>=raw["quiz"].as_array().ok_or_else(bad_ai)?.iter().filter(|q|valid(field(q,"question"),500)&&valid(field(q,"answer"),1600)&&quoted(q,field(&context["focus"],"text"))).take(3).map(|q|json!({"question":field(q,"question").trim(),"answer":field(q,"answer").trim()})).collect();
Ok(json!({"quiz":quiz,"revision":notes[0]["revision"]}))}
}
}
#[test]
fn reject_fabricated_citations() {
    let source = json!({"text":"哈希表"});
    for (i, q) in [(0, "哈希"), (1, "树形"), (9, "哈希")] {
        assert!(
            grounded(
                &json!({"answer":"x","sources":[{"index":i,"quote":q}]}),
                std::slice::from_ref(&source)
            )
            .is_none()
        )
    }
}
