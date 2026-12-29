use crate::{layout::icon, *};
use maud::{Markup, PreEscaped, html};
use std::sync::LazyLock;
pub(crate) static CATALOG: LazyLock<Vec<Value>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../app/exams/catalog.json")).unwrap());
static DATA: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("../assets/exams.json")).unwrap());
use crate::layout::sized_icon;
fn style() -> Markup {
    html! {style{(PreEscaped(format!("@scope (main:has(.room)) {{ {} }}",include_str!("../../app/exams/room.module.css").replace(".desk>section",".desk #exam>section").replace(".ring",".exam-ring"))))}}
}
pub async fn home() -> Result<Response> {
    let total: usize = CATALOG.iter().map(|v| rows(&v["q"]).len()).sum();
    let icons = [
        "chart-no-axes-gantt",
        "network",
        "layers",
        "code-xml",
        "terminal",
        "graduation-cap",
        "briefcase-business",
        "cloud",
    ];
    Ok(layout::page("/exams","考证练习室 · MindStack",html!{
 (style())
 div.room{div.wrap{
 header.cover{div{span.kicker{"MINDSTACK　/　STUDY LAB"}h1{"考证练习室"}p{"选一科，做一组。每题都有解析，错题可以单独重练。"}div.stats{(CATALOG.len())" 个科目　 /　 "(total)" 道体验题　 /　 免登录"}}div.art aria-hidden="true"{}}
 nav.serviceLinks aria-label="备考工具"{@for (k,t) in [("essay","找出项目草稿缺少的环节"),("builder","把 Excel 表格变成单选练习")]{
 a href=(field(&DATA["studio"][k],"path")){div{strong{(field(&DATA["studio"][k],"name"))}span{(t)}}(sized_icon("arrow-right","",20))}
 }}
 a.training href="/exams/training"{span{"员工培训试题模板 · 试做 3 题，免费下载 Excel 和学员试卷"}(sized_icon("arrow-right","",18))}
 div.heading{h2{"今天练哪一科？"}span{"单选题 · 不限时"}}
 ul.grid{@for (idx,i) in CATALOG.iter().enumerate(){
 @let id=field(i,"id");
 li.card{a.start href=(format!("/exams/{id}")){
 div.line{span.icon{(icon(icons[idx],""))}span.count{(rows(&i["q"]).len())" 题"}}
 h3{(field(i,"short"))}span{(field(i,"name"))}p{(field(&DATA["focus"],id))}strong{"免费试做 "(sized_icon("arrow-right","",17))}}
 a.buy href=(field(i,"url")) rel="noopener noreferrer sponsored" target="_blank" aria-label=(format!("{}，面包多购买完整版，{} 元，新窗口打开",field(i,"name"),price(i))){span{"完整版 · "(i["full"])" 题"}b{"¥"(price(i))(sized_icon("arrow-up-right","",15))}}
 }
 }}
 section.fine{h2{"练习和下载说明"}p{"体验题可直接在网页作答，进度仅保留在当前标签页。题目为 AI 辅助编写的模拟练习，非官方真题，考纲以考试机构公布为准。"}p{"完整版为本站作者的付费数字资料，含体验题。点价格在新窗口打开面包多，核对科目和实际售价后购买。付款后在商品页下载 ZIP，建议在电脑上解压后使用离线刷题器。"}}
 }}
 })?.into_response())
}
fn price(i: &Value) -> String {
    i["price"]
        .as_str()
        .map(String::from)
        .unwrap_or_else(|| i["price"].to_string())
}
pub async fn subject(axum::extract::Path(slug): axum::extract::Path<String>) -> Result<Response> {
    let path = format!("/exams/{slug}");
    if matches!(slug.as_str(), "training" | "builder" | "essay") {
        return studio(&path, &slug);
    }
    let item = CATALOG
        .iter()
        .find(|i| i["id"] == slug)
        .ok_or_else(missing)?;
    let name = field(item, "name");
    Ok(layout::page(&path,&format!("{name}免费模拟题与答案解析｜考证练习室"),html!{
 (style())
 div.room data-practice=""{div.wrap{
 a.back href="/exams"{(icon("arrow-left","w-4 h-4"))"考证练习室"}
 header.intro{div{h1{(name)}p{(rows(&item["q"]).len())" 道免费模拟题 · "(field(&DATA["focus"],&slug))}}}
 div.desk{
 div id="exam" data-key=(&slug) data-questions=(item["q"]) style="display:contents"{section.quiz{h2{(field(&item["q"][0],"stem"))}}}
 aside.shop{(sized_icon("book-open-check","",26))h2{(field(item,"short"))" · 完整版"}p{"共 "(item["full"])" 题，含本组体验题，另附 Anki 卡片和速查 PDF。"}
 a href=(field(item,"url")) rel="noopener noreferrer sponsored" target="_blank"{"面包多购买　¥"(price(item))(sized_icon("arrow-up-right","",18))}
 small{"作者自售 · 新窗口打开，以商品页为准。付款后下载 ZIP，建议在电脑上解压使用。"}}
 }
 div.fine{p{"进度仅保留在当前标签页。模拟题由 AI 辅助编写，非官方真题。考纲以考试机构公布为准。"}nav aria-label="其他科目"{@for i in CATALOG.iter().filter(|i|i["id"]!=slug){a href=(format!("/exams/{}",field(i,"id"))){(field(i,"short"))}}}}
 }}
 })?.into_response())
}
fn studio(path: &str, kind: &str) -> Result<Response> {
    let training = kind == "training";
    let builder = kind == "builder";
    let tool = &DATA["studio"][if training { "builder" } else { kind }];
    let name = if training {
        "员工培训试题模板"
    } else {
        field(tool, "name")
    };
    let sample = rows(&DATA["example"])
        .iter()
        .map(|r| {
            rows(r)
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("\t")
        })
        .collect::<Vec<_>>()
        .join("\n");
    Ok(layout::page(path,name,html!{
 style{(PreEscaped(include_str!("../../app/exams/studio.css")))@if training{(PreEscaped(include_str!("../../app/exams/training/training.css")))}}
 div class=(if training{"ms-lab training"}else{"ms-lab"}) data-kind=(if training{"builder"}else{kind}){div.ms-inner{
 a href="/exams"{"← 考证练习室"}
 header.ms-head{div{
 @if !training{span.ms-over{(if builder{"QUIZ BUILDER"}else{"ESSAY REVIEW"})}}
 h1{(name)}
 p{(if training{"“保留三天”到底算到哪天？试做 3 道书店情景题，再用模板把自己的培训流程改成课后练习。"}else if builder{"把 Excel 里的单选题变成一组可直接试做、判分和查看解析的练习。"}else{"写清楚了项目背景，却漏了你的决策？用一段软考高项草稿，检查从问题到结果的逻辑。"})}
 }
 @if !training{(PreEscaped(if builder{include_str!("../assets/builder.svg")}else{include_str!("../assets/essay.svg")}))}
 }
 div.ms-layout{div{
 @if training{
 div id="exam" data-key="training" data-questions=(include_str!("../../app/exams/training/sample.json")){}
 p.ms-note{"虚构书店案例，AI 辅助编制。答题在本页完成，刷新后进度清空。"}
 }@else{
 form.ms-editor id="studio" autocomplete="off" data-sample=(if builder{sample.as_str()}else{field(&DATA,"sample")}){
 @if builder{
 div.ms-row{h2{"导入你的题目"}a.ms-lite download="单选题模板.csv" href="/exams/template.csv"{"下载模板 ↓"}}
 label for="bank-name"{"练习名称（必填）"}input id="bank-name" name="title" pattern=r".*\S.*" required maxlength="50" value="我的专项练习";
 label for="csv"{"题目表格（必填）"}p id="csv-help"{"从 Excel 连表头复制七列，或导入 UTF-8 编码的 CSV。每题一行，最多 5 题，四选一。"}
 div.ms-row.ms-tools{label.ms-file{"导入 CSV" input type="file" id="csv-file" accept=".csv,.tsv,.txt" aria-label="导入 CSV";}button.ms-lite type="button" id="sample"{"填入示例"}button.ms-lite type="button" id="clear"{"清空"}}
 textarea id="csv" name="table" placeholder="题目　A　B　C　D　答案　解析" aria-describedby="csv-help studio-error" required spellcheck="false" rows="6"{}
 }@else{
 div.ms-row{h2{"检查你的草稿"}button.ms-lite type="button" id="sample"{"填入示例"}}
 label for="keywords"{"题目关键词（选填）"}input id="keywords" maxlength="100" placeholder="例如 风险、沟通、进度";
 label for="draft"{"中文草稿（必填）"}p{"每段另起一行，至少 20 个汉字。请先去除姓名、单位和客户信息。"}
 textarea id="draft" required spellcheck="false" rows="8" placeholder="从一段真实的项目经历开始……"{}
 div.ms-row{small id="size"{"0 / 800 字符"}button.ms-lite type="button" id="clear"{"清空"}}
 }
 div role="alert" id="studio-error"{}
 button.ms-main type="submit"{(if builder{"校验并生成练习　→"}else{"生成诊断报告　→"})}
 }
 div id="exam" data-key=(kind){}
 p.ms-note{"免费体验 · "(field(tool,"preview"))"输入内容在当前浏览器处理，不上传原文。刷新或离开前请保存自己的原稿。"}
 }
 }
 aside{
 @if training{section.ms-info id="samples"{h2{"免费拿走这套样题"}p{"含 3 题、培训条款、学员卷、讲师解析、Excel 出处表、问卷星导入文本和离线练习网页。"}
 a.ms-main download="门店培训三题样品.zip" href="/training/bookstore-3.zip"{(sized_icon("download","",18))" 下载样品包 ZIP"}a download="培训单选题模板.csv" href="/training/template.csv"{(sized_icon("file-spreadsheet","",17))" 只下载七列 CSV 模板"}}
 }
 section.ms-sale{@if training{h2{"已有题目，想自己出卷？"}p{"用自定义题库生成器，把七列表格转成可以离线答题的网页。自备题目和解析，工具不会自动出题。"}a.try href="/exams/builder"{"免费试做最多 5 题 "(sized_icon("arrow-right","",17))}p{"电脑版一次最多 500 题，可导出独立 HTML，支持判分和错题重练。原文摘录需自行写入解析栏。"}a.ms-main href=(field(tool,"url")) rel="sponsored noopener noreferrer" target="_blank"{"面包多购买工具 ¥"(price(tool))" "(sized_icon("arrow-up-right","",17))}small{"作者自售，一次付费。下载 ZIP 后解压，用电脑 Chrome 或 Edge 打开。仅含工具，不含定制出题服务。"}}@else{span.ms-over{"OFFLINE EDITION"}h2{"电脑离线完整版"}
 p{"一次购买，无需订阅或 API 密钥。"}ul{@for v in rows(&tool["benefits"]){li{(v.as_str().unwrap_or_default())}}}
 a.ms-main href=(field(tool,"url")) target="_blank" rel="noopener noreferrer sponsored"{"面包多购买　¥"(price(tool))" ↗"}
 small{"作者自售 · 新窗口打开，以商品页为准。付款后下载 ZIP，完整解压，用电脑 Chrome 或 Edge 打开 index.html。"}}}
 @if !training{section.ms-info{
 h2{(if builder{"题目从哪里来？"}else{"先试一段，再读报告"})}
 p{(if builder{"用自己的题目和解析，或点「填入示例」先试做 3 道挣值计算题。仅支持单选。"}else{"点「填入示例」，看看缺少复盘的草稿会得到什么提示。轻量分类模型可能误判，不能用于评分或查重。"})}
 @if builder{a href="/exams/training"{"下载员工培训试题模板 →"}br;}
 @let other=&DATA["studio"][if builder{"essay"}else{"builder"}];
 a href=(field(other,"path")){(field(other,"name"))" →"}br;a href="/exams/ruankao-gaoxiang"{"软考高项模拟练习 →"}
 }}
 }
 }
 section.ms-faq{@if training{(PreEscaped(r#"<h2>怎么把培训材料改成单选题？</h2>
        <h3>先找新人最容易做错的一步</h3>
        <p>把“顾客可以保留几天”换成“8 日下午收到通知，哪天几点前要来取”。在原文里圈出起算日、保留天数和闭店时间。每个错误选项只改变一个条件，讲解时就能看出学员漏看了哪里。</p>
        <h3>怎样编辑 Excel 题库？</h3>
        <p>模板第一行保留题目、A、B、C、D、答案、解析七列，答案填一个大写字母。编辑后从 Excel 连表头复制，或另存为 CSV UTF-8，再到<a href="/exams/builder">自定义题库生成器</a>导入。暂不直接读取 xlsx。</p>
        <h3>如何将试题导入问卷星？</h3>
        <p>解压后打开 07 号文本，在问卷星的在线考试中选择文本导入。粘贴后逐题检查题目、答案和解析，确认无误再使用。格式可参考<a href="https://www.wjx.cn/Help/Help.aspx?helpid=252" target="_blank" rel="noopener noreferrer">问卷星导入说明</a>。</p>
        <h3>给学员发哪个文件？</h3>
        <p>先发 01 号材料和 02 号试卷。讲解时再发 03 号解析。离线网页和表格内含答案，适合自测，不适合保密考试。只分发你有权使用的内容。</p>"#))}@else{h2{"使用说明"}@for faq in rows(&tool["faq"]){div{h3{(faq[0].as_str().unwrap_or_default())}p{(faq[1].as_str().unwrap_or_default())}}}}}
 }}
 })?.into_response())
}
pub async fn template() -> Response {
    let csv = rows(&DATA["example"])
        .iter()
        .map(|r| {
            rows(r)
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(",")
        })
        .collect::<Vec<_>>()
        .join("\r\n");
    (
        [(header::CONTENT_TYPE, "text/csv; charset=utf-8")],
        format!("\u{feff}{csv}"),
    )
        .into_response()
}
