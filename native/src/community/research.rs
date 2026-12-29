use super::*;
use crate::layout::icon;
use maud::{PreEscaped, html};
const MENUS: [(&str, &str, &str); 6] = [
    ("workspace", "工作台", "layout-dashboard"),
    ("sheets", "电子表格", "table-2"),
    ("config", "配置中心", "sliders-vertical"),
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

 style{(PreEscaped(include_str!("../../assets/research.css")))"#research-host [hidden]{display:none!important}#research-host .model-popup{position:absolute;inset:100% 0 auto;background:white;z-index:21;padding:8px;border-radius:12px;max-height:280px;overflow:auto;box-shadow:0 8px 24px #1112}#research-host .model-popup button{display:block;text-align:left;font-size:13px;padding:8px;width:100%}#research-host .model-popup button:hover{background:#eff6ff}"}
 div id="research-host" class="min-h-[calc(100vh-4rem)] bg-[#F7F9FC] flex flex-col lg:flex-row" data-uid=(user.unwrap_or_default()) data-url=(ws.as_ref().map(|u|u.as_str()).unwrap_or("")) data-menu=(menu){
 aside class="w-full min-w-0 lg:w-64 bg-white border-r border-gray-100 flex flex-col justify-between shrink-0"{
 div{div class="h-16 flex items-center px-6 border-b border-gray-50 gap-2.5"{div class="w-8 h-8 rounded-lg bg-gradient-to-br from-blue-500 to-indigo-500 flex items-center justify-center text-white shadow-sm"{(icon("microscope","w-4 h-4"))}span class="font-bold text-base text-gray-800"{"深度研究"}}
 nav class="mt-3 lg:mt-5 px-3 flex gap-1 overflow-x-auto pb-2 lg:block lg:space-y-1 lg:pb-0" aria-label="Research 工作区"{@for(key,title,sym)in MENUS{
 button data-tab=(key) aria-pressed=(key==menu) class=(if key==menu{"shrink-0 lg:w-full flex items-center px-4 py-3 rounded-xl text-sm font-medium transition-all duration-200 bg-blue-50 text-blue-600"}else{"shrink-0 lg:w-full flex items-center px-4 py-3 rounded-xl text-sm font-medium transition-all duration-200 text-gray-500 hover:bg-gray-50 hover:text-gray-800"}) data-on=("shrink-0 lg:w-full flex items-center px-4 py-3 rounded-xl text-sm font-medium transition-all duration-200 bg-blue-50 text-blue-600") data-off=("shrink-0 lg:w-full flex items-center px-4 py-3 rounded-xl text-sm font-medium transition-all duration-200 text-gray-500 hover:bg-gray-50 hover:text-gray-800"){(icon(sym,"w-4 h-4 mr-3 text-gray-400"))(title)}}}
 div class="mt-2 lg:mt-6 px-3 pb-3 lg:pb-0"{a href="/projects" class="w-full flex items-center px-4 py-2.5 rounded-xl text-xs font-medium text-gray-400 hover:bg-gray-50 hover:text-gray-600 transition-all"{(icon("arrow-right","w-3.5 h-3.5 mr-2 rotate-180"))"返回关于"}}}
 div class="hidden lg:block p-4 border-t border-gray-50"{div class="bg-gray-50 border border-gray-100 rounded-2xl p-4"{div class="flex items-center justify-between mb-3"{span class="text-[10px] font-semibold text-gray-400 uppercase tracking-wider"{"系统状态"}div class="flex items-center"{span class="w-2 h-2 rounded-full mr-1.5 bg-green-500"{}span class="text-[10px] font-medium text-green-600" role="status" id="research-state"{"就绪"}}}
 div class="grid grid-cols-2 gap-y-2 text-[10px]"{div{span class="text-gray-400 block"{"Agent 总数"}span class="font-bold text-gray-800 text-sm"{(rows(&data["nodes"]).len())}}div{span class="text-gray-400 block"{"已完成"}span class="font-bold text-gray-800 text-sm" id="completed-nodes"{"0"}}}
 div class="w-full bg-gray-200 h-1 rounded-full overflow-hidden mt-2"{div class="bg-blue-500 h-1 rounded-full transition-all duration-500" style="width:0" id="research-progress"{}}
 div class="mt-3 pt-3 border-t border-gray-100"{div class="flex items-center justify-between mb-1.5"{span class="text-[10px] font-semibold text-gray-400 uppercase tracking-wider flex items-center gap-1"{(icon("coins","w-3 h-3"))"积分余额"}button class="text-[10px] text-gray-400 hover:text-blue-500 transition-colors" title="刷新余额" data-refresh-balance=""{(icon("refresh-cw","w-3 h-3"))}}
 div class="flex items-baseline gap-1.5"{span class="font-bold text-sm text-red-500" id="research-points" data-balance=""{"—"}span class="text-[9px] text-gray-400"{"/ 2000 每次研究"}}
 @if user.is_none(){p class="text-[9px] text-amber-500 mt-1"{"请先登录"}}}}}
 }
 div class="flex-1 flex flex-col min-w-0"{
 div class="bg-white border-b border-gray-100 px-6 py-3 flex items-center justify-between shrink-0 flex-wrap gap-3"{
 div class="flex items-center gap-3"{span class="text-xs text-gray-400"{"快捷:"}div class="relative"{button class="flex items-center gap-2 px-3 py-1.5 bg-gray-50 border border-gray-200 hover:border-gray-300 rounded-lg text-xs font-medium text-gray-700 transition-all" data-disclosure="quick-actions" aria-expanded="false"{span{"新建研报"}(icon("chevron-down","w-3.5 h-3.5 text-gray-400"))}
 div.model-popup id="quick-actions" hidden{button data-jump-research="config"{"新建研报"}button data-jump-research="history"{"历史研报"}button data-jump-research="sheets"{"电子表格"}}}}
 div class="flex items-center gap-3"{
 div class="hidden sm:flex items-center gap-1.5 px-3 py-1.5 bg-amber-50 border border-amber-200 rounded-lg"{(icon("coins","w-3.5 h-3.5 text-amber-500"))span class="text-xs font-bold text-amber-700" data-balance=""{"—"}}
 button class="flex items-center gap-1.5 px-3.5 py-1.5 bg-blue-500 hover:bg-blue-600 text-white rounded-lg text-xs font-medium transition-all shadow-sm" data-jump-research="config"{(icon("plus","w-3.5 h-3.5"))"新建研报"}
 div class="w-px h-5 bg-gray-200"{}div class="relative"{button class="p-1.5 text-gray-400 hover:text-gray-600 transition-colors rounded-lg hover:bg-gray-50 relative" title="通知" data-disclosure="research-notices" aria-expanded="false"{(icon("bell","w-4 h-4"))}div.model-popup id="research-notices" hidden style="left:auto;width:200px"{a href="/notifications"{"查看通知"}}}
 div class="w-px h-5 bg-gray-200"{}@if user.is_none(){a class="relative text-xs font-black tracking-widest transition-colors duration-300 px-4 py-2 rounded-xl border border-gray-200 text-gray-600 hover:bg-blue-50 hover:text-blue-700 hover:border-blue-200" href="/login"{"登录"}}@else{a class="relative text-xs font-black tracking-widest transition-colors duration-300 px-4 py-2 rounded-xl border border-gray-200 text-gray-600 hover:bg-blue-50 hover:text-blue-700 hover:border-blue-200" href="/profile"{"个人资料"}}
 }}
 main class="flex-1 overflow-y-auto"{
 p id="research-error" role="alert" class="mx-6 mt-4 rounded-xl bg-red-50 p-4 text-red-700" hidden{}
 section class="p-6 max-w-3xl mx-auto space-y-6" data-section="config" hidden[menu!="config"]{
 div class="border-b border-gray-100 pb-4"{h1 class="text-lg font-bold text-gray-800"{"新建深度研报"}p class="text-xs text-gray-400 mt-1"{"设置研究主题，多 Agent 将自动完成全网采集、大纲规划与报告编写"}}
 div class="bg-gradient-to-r from-amber-50 to-orange-50 border border-amber-200 rounded-2xl p-4 flex items-center justify-between"{div class="flex items-center gap-3"{div class="w-10 h-10 rounded-full bg-amber-100 text-amber-600 flex items-center justify-center"{(icon("coins","w-5 h-5"))}
 div{h4 class="text-sm font-bold text-amber-900"{"深度研究服务"}p class="text-xs text-amber-700 mt-0.5"{"每次生成消耗 2000 积分"}}}
 div class="text-right"{p class="text-[10px] text-amber-600 uppercase tracking-wider"{"当前余额"}p class="text-lg font-bold text-red-500" data-balance=""{"—"}}}
 form class="bg-white border border-gray-100 rounded-2xl p-6 shadow-sm space-y-6" id="research-config"{
 div class="space-y-2"{label class="block text-xs font-semibold text-gray-500" for="topic"{"研究主题"}textarea class="w-full text-sm p-4 border border-gray-200 rounded-xl bg-gray-50/50 focus:bg-white focus:outline-none focus:ring-2 focus:ring-blue-500/20 focus:border-blue-500 transition-all" required rows="4" id="topic" maxlength="500" placeholder="请输入研究主题..."{"分析苹果公司2026年财报，重点关注营收增长、手机业务等方面的表现，给出投资建议"}}
 div class="grid grid-cols-1 md:grid-cols-2 gap-6"{
 div class="relative"{label class="block text-xs font-semibold text-gray-500 mb-1.5" for="research-model"{"大语言模型"}div class="relative"{
 input class="w-full text-sm p-3 pr-10 border border-gray-200 rounded-xl bg-gray-50/50 focus:bg-white focus:outline-none focus:ring-2 focus:ring-blue-500/20 focus:border-blue-500 transition-all font-mono text-gray-700" id="research-model" value="mimo-v2.5-pro" required placeholder="输入模型名称或选择预设";
 button type="button" class="absolute right-3 top-1/2 -translate-y-1/2 text-gray-400 hover:text-gray-600" aria-expanded="false" aria-label="选择预设" data-disclosure="model-list"{(icon("chevron-down","w-4 h-4 transition-transform"))}}
 div.model-popup id="model-list" hidden{@for g in rows(&data["models"]){strong class="text-xs text-gray-400"{(field(g,"label"))}
 @for m in rows(&g["models"]){button type="button" data-preset=(field(m,"value")){(field(m,"label"))}}}}
 }
 div class="relative"{label class="block text-xs font-semibold text-gray-500 mb-1.5 flex items-center gap-1" for="language"{(icon("globe","w-3 h-3"))"生成语言"}
 button type="button" class="w-full text-sm p-3 border border-gray-200 rounded-xl bg-gray-50/50 flex items-center justify-between hover:border-gray-300 transition-all" data-disclosure="language-list" aria-expanded="false"{span class="text-gray-700" id="language"{"中文"}(icon("chevron-down","w-4 h-4 text-gray-400 transition-transform"))}
 div.model-popup id="language-list" hidden{@for l in rows(&data["languages"]){button type="button" data-lang=(field(l,"value")) data-guide=(field(l,"guideline")){(field(l,"label"))}}}}
 div class="md:col-span-2"{label class="block text-xs font-semibold text-gray-500 mb-1.5" for="sections"{"最大章节数 (" span id="section-count"{"5"}" 章)"}input class="w-full accent-blue-500 mt-3" id="sections" type="range" min="3" max="10" value="5";}}
 div class="border-t border-gray-50 pt-4 space-y-4"{div class="grid grid-cols-1 sm:grid-cols-3 gap-4"{
 @for(k,t,on)in[("follow","遵守写作准则",true),("verbose","详细日志",true),("human","人工反馈审阅",false)]{label class="flex items-center gap-2 cursor-pointer text-xs"{input class="w-4 h-4 rounded accent-blue-500" id=(k) type="checkbox" checked[on];span class=(if k=="human"{"text-blue-600 font-semibold"}else{"text-gray-600 font-semibold"}){(t)}}}}
 div class="grid grid-cols-1 sm:grid-cols-2 gap-4"{div{label class="block text-xs font-semibold text-gray-500 mb-1.5" for="revisions"{"计划修订次数"}input class="w-full text-sm p-2.5 border border-gray-200 rounded-lg bg-gray-50/50" id="revisions" type="number" min="0" max="10" required value="3";}
 div{label class="block text-xs font-semibold text-gray-500 mb-1.5" for="guidelines"{"写作准则（附加）"}input class="w-full text-xs p-2.5 border border-gray-200 rounded-lg bg-gray-50/50" id="guidelines" value="报告必须使用中文撰写";}}}
 div class="border-t border-gray-50 pt-6 space-y-3"{div class="flex items-center justify-between text-xs"{span class="text-gray-500"{"本次操作将消耗"}span class="font-bold text-amber-600 flex items-center gap-1"{(icon("coins","w-3.5 h-3.5"))"2000 积分"}}
 button class="w-full py-4 bg-blue-500 hover:bg-blue-600 disabled:bg-gray-300 disabled:cursor-not-allowed text-white text-sm font-bold rounded-xl transition-all shadow-md shadow-blue-500/10 flex items-center justify-center gap-2" type="submit" id="launch" disabled[user.is_none()]{@if user.is_none(){(icon("circle-alert","w-4 h-4"))"请先登录"}@else{"开始生成研报"}}}
 }}
 div id="research-tools" hidden[menu=="config"]{
 header{h1 id="section-name"{"电子表格"}}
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
 }}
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
