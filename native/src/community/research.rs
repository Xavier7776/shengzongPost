use super::*;
use maud::{PreEscaped, html};
const MENUS: [(&str, &str, &str); 6] = [
    ("workspace", "工作台", "layout-dashboard"),
    ("sheets", "电子表格", "table-2"),
    ("config", "配置中心", "sliders-horizontal"),
    ("history", "历史研报", "list-todo"),
    ("logs", "运行日志", "file-text"),
    ("preferences", "设置", "settings"),
];
pub(super) fn endpoint() -> Option<url::Url> {
    let s = [
        "MINDSTACK_RESEARCH_URL",
        "GPT_RESEARCHER_URL",
        "NEXT_PUBLIC_GPT_RESEARCHER_URL",
    ]
    .into_iter()
    .filter_map(|k| env::var(k).ok())
    .find(|s| !s.is_empty())?;
    let mut u = url::Url::parse(&s).ok()?;
    if !u.username().is_empty()
        || u.password().is_some()
        || u.query().is_some()
        || u.fragment().is_some()
    {
        return None;
    }
    let protocol = match u.scheme() {
        "https" | "wss" => "wss",
        "ws" | "http" if matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")) => "ws",
        _ => return None,
    };
    u.set_scheme(protocol).ok()?;
    Some(u)
}
fn socket() -> Option<url::Url> {
    let mut u = endpoint()?;
    let path = u.path().trim_end_matches('/');
    if !path.ends_with("/ws") {
        u.set_path(&format!("{path}/ws"));
    }
    Some(u)
}
pub(super) async fn page(
    auth: Option<Extension<Auth>>,
    h: HeaderMap,
    RawQuery(raw): RawQuery,
) -> Result<Response> {
    let user = match auth.as_ref().and_then(|a| a.0.0.as_ref()) {
        Some(c) => match c.actor(&h).await {
            Ok(a) => Some(a.id),
            Err(Failure(StatusCode::UNAUTHORIZED, _)) => None,
            Err(e) => return Err(e),
        },
        None => None,
    };
    let ws = user.and_then(|_| socket());
    let menu = if routes::params(raw)["view"] == "sheets" {
        "sheets"
    } else {
        "config"
    };
    let data: Value = serde_json::from_str(include_str!("../../assets/research.json")).unwrap();
    let mut response=layout::page("/skills/research","深度研究 · 多 Agent 协作",html!{
 style{(PreEscaped(include_str!("../../assets/research.css")))}
 div id="research-host" data-uid=(user.unwrap_or_default()) data-url=(ws.as_ref().map(|u|u.as_str()).unwrap_or("")) data-menu=(menu){
 aside{
 a href="/" class="flex items-center gap-2 font-bold text-base"{(layout::icon("arrow-left","w-4 h-4"))"深度研究"}
 nav aria-label="Research 工作区"{@for(key,title,icon)in MENUS{button data-tab=(key) aria-pressed=(key==menu){(layout::icon(icon,"w-4 h-4"))(title)}}}
 @if user.is_none(){a href="/login" class="text-blue-600 font-bold"{"登录"}}@else{p{"积分 " b id="research-points"{"—"}small{" / 2000 每次研究"}}}
 }
 main{
 header{h1 id="section-name"{(if menu=="sheets"{"电子表格"}else{"配置中心"})}span id="research-state" role="status"{}}
 p id="research-error" role="alert" hidden{}
 section data-section="config" hidden[menu!="config"]{
 h2{"研究配置"}p{"设置研究主题，多 Agent 将自动完成全网采集、大纲规划与报告编写"}
 form id="research-config"{
 label{"研究主题" textarea required rows="4" id="topic" maxlength="500" placeholder="请输入研究主题..."{"分析苹果公司2026年财报，重点关注营收增长、手机业务等方面的表现，给出投资建议"}}
 div.pair{label{"研究模型" select id="research-model"{@for g in rows(&data["models"]){optgroup label=(field(g,"label")){@for m in rows(&g["models"]){option selected[m["value"]=="mimo-v2.5-pro"] value=(field(m,"value")){(field(m,"label"))}}}}}}
 label{"报告语言" select id="language"{@for l in rows(&data["languages"]){option value=(field(l,"value")) data-guide=(field(l,"guideline")){(field(l,"label"))}}}}}
 div.pair{label{"最大章节数" input id="sections" type="number" min="1" max="20" required value="5";}label{"最大计划修订次数" input id="revisions" type="number" min="0" max="10" required value="3";}}
 label{"写作指南" textarea rows="3" id="guidelines" placeholder="可选，输入具体要求"{}}
 div.options{@for(k,t,on)in[("follow","遵循指南",true),("verbose","详细日志",true),("human","人工审阅计划",false)]{label{input id=(k) type="checkbox" checked[on];(t)}}}
 button.primary type="submit" id="launch"{"🚀 开始生成研报（消耗 2000 积分）"}
 }}
 section data-section="workspace" hidden{
 div.options{h2{"多 Agent 协作流程"}button data-task="stop"{"取消生成"}}
 div.flow{@for node in rows(&data["nodes"]){div data-node=(field(node,"id")){(field(node,"icon"))strong{(field(node,"name"))}small{(field(node,"role"))}}}}
 h2{"任务进度"}@for row in rows(&data["tasks"]){div.task{(field(row,"name"))small{(field(row,"agent"))}}}
 div id="human-review" hidden{pre id="research-plan"{}textarea id="feedback" placeholder="留空提交表示接受当前计划。"{}button.primary data-task="feedback"{"提交反馈"}}
 div.options{h2{"研报内容"}button data-task="copy"{"复制全文"}button data-task="download"{"下载 Markdown"}}
 pre id="research-content"{}h2{"实时日志"}pre id="live-log"{}
 }
 section data-section="history" hidden{h2{"历史研报"}div id="report-list"{}}
 section data-section="logs" hidden{h2{"运行日志"}pre id="all-logs"{}}
 section data-section="preferences" hidden{h2{"设置"}p{"每次生成研报消耗 2000 积分。"}a href="/profile"{"个人资料"}}
 section data-section="sheets" hidden[menu!="sheets"]{
 div.options{h2{"研究表格"}button data-task="previous"{"上一页"}button data-task="next"{"下一页"}button data-task="left"{"向左"}button data-task="right"{"向右"}button data-task="backup"{"下载副本"}button.primary data-task="save"{"保存表格"}}
 div.options role="toolbar" aria-label="表格工具"{
 @for (task,label) in [("undo","撤销"),("redo","重做"),("bold","加粗"),("italic","斜体"),("center","居中"),("merge","合并单元格"),("unmerge","取消合并"),("addrow","添加行"),("addcol","添加列"),("addsheet","新建工作表"),("rename","重命名")]{button data-task=(task){(label)}}
 }
 div id="sheets"{}div id="formula-bar"{span id="address"{"A1"}label for="formula"{"fx"} input id="formula" aria-label="公式栏" placeholder="输入值或公式";}div id="cells"{}
 }
 }
 }
 })?.into_response();
    if let Some(u) = ws {
        let csp = format!(
            "default-src 'self'; connect-src 'self' {}; script-src 'self' 'wasm-unsafe-eval'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; img-src 'self' https: data:; style-src 'self' 'unsafe-inline'; form-action 'self'",
            u.origin().ascii_serialization()
        );
        response.headers_mut().insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_str(&csp).map_err(|_| bad())?,
        );
    }
    Ok(response)
}
