use super::*;
use std::{sync::LazyLock, time::Duration};
static PROMPTS: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("prompts.json")).expect("learning prompts"));
pub(super) fn prompt(name: &str) -> &'static str {
    field(&PROMPTS, name)
}
pub(super) struct Model {
    key: String,
    staff: bool,
}
impl Model {
    pub(super) async fn new(c: &Config, user: i32, peer: SocketAddr, target: &str) -> Result<Self> {
        if user < 0 && std::env::var("NOTES_GUEST_AI").as_deref() != Ok("true") {
            return Err(Failure(StatusCode::FORBIDDEN, "当前访客空间未开启 AI。"));
        }
        let key = if cfg!(test) {
            String::from("fixture")
        } else {
            std::env::var("OPENCODE_GO_API_KEY")
                .unwrap_or_default()
                .trim()
                .to_owned()
        };
        if key.is_empty() {
            return Err(Failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "当前空间未配置 AI。",
            ));
        }
        let action = match target {
            "plan" => "study-plan",
            "assessment" => "study-quiz",
            "question" => "question-format",
            "insights" => "note-insights",
            "learning" => "note-learning",
            _ => "note-analysis",
        };
        likes::attempts(
            &c.db,
            &c.throttle,
            action,
            &user.to_string(),
            &peer.ip().to_string(),
            30,
            60,
            3600,
        )
        .await?;
        Ok(Self {
            key,
            staff: matches!(target, "plan" | "question" | "assessment"),
        })
    }
    pub(super) async fn ask(&self, task: &str, input: Value) -> Result<Value> {
        self.send(prompt(task), json!(input.to_string())).await
    }
    pub(super) async fn send(&self, system: &str, input: Value) -> Result<Value> {
        if cfg!(test) {
            return fixture(system, &input);
        }
        let (endpoint, model, timeout) = if self.staff {
            (
                "https://opencode.ai/inference/go/v1/chat/completions",
                "glm-5.3-flash",
                35,
            )
        } else {
            (
                "https://opencode.ai/inference/go/openai/v1/chat/completions",
                "deepseek-v4.1-flash",
                50,
            )
        };
        let body = json!({"model":model,"stream":false,"max_tokens":if system==prompt("assessment"){1800}else if system==prompt("plan"){2300}else{6000},"temperature":if self.staff{0.2}else{0.15},"messages":[{"role":"system","content":system},{"role":"user","content":input}]});
        let mut res = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(timeout))
            .build()
            .map_err(|_| bad_ai())?
            .post(endpoint)
            .bearer_auth(&self.key)
            .header("Content-Type", "application/json")
            .header("User-Agent", "MindStack-Study/1.0")
            .header(
                "x-opencode-session",
                format!("{:032x}", u128::from_le_bytes(session::random()?)),
            )
            .body(body.to_string())
            .send()
            .await
            .map_err(|_| bad_ai())?;
        if res.status() == StatusCode::TOO_MANY_REQUESTS {
            return Err(Failure(
                StatusCode::TOO_MANY_REQUESTS,
                "用量受限，请稍后重试。",
            ));
        }
        if !res.status().is_success() {
            return Err(bad_ai());
        }
        let mut bytes = vec![];
        while let Some(chunk) = res.chunk().await.map_err(|_| bad_ai())? {
            if bytes.len() + chunk.len() > 512000 {
                return Err(bad_ai());
            }
            bytes.extend_from_slice(&chunk)
        }
        let response: Value = serde_json::from_slice(&bytes).map_err(|_| bad_ai())?;
        let choice = &response["choices"][0];
        if choice["finish_reason"] == "length" {
            return Err(bad_ai());
        }
        let raw = field(&choice["message"], "content").trim();
        let clean = raw
            .trim_start_matches("```json")
            .trim_start_matches("```JSON")
            .trim_matches('`')
            .trim();
        let result: Value = serde_json::from_str(clean).map_err(|_| bad_ai())?;
        if !result.is_object() || result.to_string().contains("\\u0000") {
            return Err(bad_ai());
        }
        Ok(result)
    }
}
#[cfg(not(test))]
fn fixture(_: &str, _: &Value) -> Result<Value> {
    unreachable!()
}
#[cfg(test)]
fn fixture(system: &str, input: &Value) -> Result<Value> {
    let data: Value = serde_json::from_str(input.as_str().unwrap_or("null")).unwrap();
    if system == prompt("assessment") {
        assert_eq!(data.as_object().unwrap().len(), 3);
        assert!(field(&data, "reference").contains("class AgentLoop"));
        assert!(field(&data, "question").contains("Java"));
        return match field(&data, "answer") {
            "暂时失败" => Err(bad_ai()),
            "格式错误" => Ok(json!({"score":105})),
            _ => Ok(
                json!({"score":65,"feedback":"写出了循环和停止条件，缺少工具调用结果回填。","practice":"按调用 ID 逐一记录工具结果，再请求模型。"}),
            ),
        };
    }
    if system == prompt("question") {
        return Ok(data);
    }
    if system == prompt("plan") {
        return Ok(json!({"explanation":"按原计划进行","changes":[]}));
    }
    if system == prompt("format") {
        return Ok(
            json!({"title":"笔记","folder":"待定","kinds":vec!["paragraph";rows(&data).len()]}),
        );
    }
    if system.starts_with(prompt("analyze")) {
        assert!(field(&input[1]["image_url"], "url").starts_with("data:image/png;base64,"));
        return Ok(
            json!({"title":"截图测试","summary":"截图内容","folder":"待定","heading":"","points":[],"code":"","explanation":"","uncertain":"","quiz":[],"match":0,"relation":"new","confidence":"high"}),
        );
    }
    let text = if system == prompt("insights") {
        field(&data[0], "body")
    } else if system == prompt("quiz") {
        field(&data["focus"], "text")
    } else {
        field(&data["passages"][0], "text")
    };
    let quote = short(text, 30);
    Ok(
        json!({"answer":"回答","sources":[{"index":1,"quote":quote}],"quiz":[{"question":"问题","answer":"答案","quote":quote}],"links":[{"index":1,"reason":"相关"}],"points":[{"index":1,"point":"重点","quote":quote}],"path":[{"index":1,"task":"回顾","reason":"相关"}]}),
    )
}
