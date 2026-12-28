html! {
    div class="min-h-screen pt-24 pb-16"{
        div class="max-w-[860px] mx-auto px-6 lg:px-8"{
            a href="/skills" class="inline-flex items-center text-gray-400 hover:text-blue-600 transition-colors mb-8 group font-bold uppercase tracking-widest text-xs"{ (icon("arrow-left","w-4 h-4 mr-2 group-hover:-translate-x-2 transition-transform duration-300")) "返回技能列表"}
            div class="bg-white rounded-2xl border border-gray-100 shadow-sm p-8 mb-8"{
                div class="flex items-center gap-3 mb-5"{
                    span class=(badge){ (label) }
                    span class="flex items-center gap-1.5 text-sm text-gray-400"{ (icon(if github{"github"}else{"globe"},"w-4 h-4"))  (field(&s,"source_type")) } }
                h1 class="text-3xl md:text-4xl font-black text-gray-900 tracking-tight mb-5 leading-tight"{ (name) }    @if !summary.is_empty(){
                    p class="text-lg text-gray-700 leading-relaxed mb-6 font-medium"{ (summary) }}
                div class="grid grid-cols-2 md:grid-cols-4 gap-4 pt-5 border-t border-gray-100"{
                    div class="flex items-center gap-2"{ (icon("star","w-4 h-4 text-amber-400 fill-amber-400"))
                        div {
                            div class="text-sm font-bold text-gray-900"{(digits(s["stars"].as_u64().unwrap_or_default()))}
                            div class="text-[10px] text-gray-400 uppercase tracking-wider"{"Stars"} } }
                    div class="flex items-center gap-2"{ (icon("clock","w-4 h-4 text-gray-400"))
                        div {
                            div class="text-sm font-bold text-gray-900"{(field(&s,"updated_at").get(..10).unwrap_or_default())}
                            div class="text-[10px] text-gray-400 uppercase tracking-wider"{"更新时间"} } }
                    div class="flex items-center gap-2"{ (icon("layers","w-4 h-4 text-gray-400"))
                        div {
                            div class="text-sm font-bold text-gray-900"{(tags.len())}
                            div class="text-[10px] text-gray-400 uppercase tracking-wider"{"标签数"} } }
                    div class="flex items-center gap-2"{ (icon("book-open","w-4 h-4 text-gray-400"))
                        div {
                            div class="text-sm font-bold text-gray-900"{(body.encode_utf16().count().div_ceil(500))}
                            div class="text-[10px] text-gray-400 uppercase tracking-wider"{"阅读分钟"} } } }    @if !tags.is_empty(){
                    div class="flex flex-wrap gap-2 mt-5 pt-5 border-t border-gray-100"{ @for tag in tags{
                            span  class="text-xs font-bold uppercase tracking-widest bg-gray-50 text-gray-500 px-3 py-1 rounded-lg border border-gray-100 flex items-center gap-1.5"{ (icon("tag","w-3 h-3"))  (tag.as_str().unwrap_or_default()) }} }}
                a href=(&url) target="_blank" rel="noopener noreferrer" class="inline-flex items-center gap-2 mt-5 px-4 py-2 bg-gray-900 text-white text-sm font-bold rounded-xl hover:bg-gray-800 transition-colors"{ (icon("github","w-4 h-4")) "查看 GitHub 仓库" (icon("external-link","w-3.5 h-3.5")) } }
            div class="bg-white rounded-2xl border border-gray-100 shadow-sm p-8 mb-8"{
                h2 class="text-xl font-black text-gray-900 mb-6 pb-3 border-b border-gray-100 flex items-center gap-2"{ (icon("zap","w-5 h-5 text-blue-500")) "详细介绍"}
                div class="mb-6"{
                    h3 class="text-base font-bold text-gray-800 mb-2 flex items-center gap-2"{ (icon("target","w-4 h-4 text-blue-500")) "项目简介"}
                    p class="text-gray-600 leading-relaxed"{ (intro) } }    @if !features.is_empty(){
                    div class="mb-6"{
                        h3 class="text-base font-bold text-gray-800 mb-3 flex items-center gap-2"{ (icon("rocket","w-4 h-4 text-blue-500")) "主要特性"}
                        ul class="space-y-2"{ @for feature in features{
                                li  class="flex items-start gap-2 text-gray-600"{
                                    span class="text-blue-500 mt-1.5 flex-shrink-0"{"•"}
                                    span {(feature)} }} } }}
                div class="mb-6"{
                    h3 class="text-base font-bold text-gray-800 mb-3 flex items-center gap-2"{ (icon("users","w-4 h-4 text-blue-500")) "适用场景"}
                    div class="grid grid-cols-1 md:grid-cols-2 gap-3"{ @if category=="coding"{
                            div class="bg-blue-50 rounded-xl p-3 text-sm text-blue-800"{"代码审查与优化"}
                            div class="bg-blue-50 rounded-xl p-3 text-sm text-blue-800"{"自动化测试编写"}
                            div class="bg-blue-50 rounded-xl p-3 text-sm text-blue-800"{"文档生成与维护"}
                            div class="bg-blue-50 rounded-xl p-3 text-sm text-blue-800"{"代码重构建议"} }  @if category=="research"{
                            div class="bg-violet-50 rounded-xl p-3 text-sm text-violet-800"{"论文阅读与总结"}
                            div class="bg-violet-50 rounded-xl p-3 text-sm text-violet-800"{"实验设计与分析"}
                            div class="bg-violet-50 rounded-xl p-3 text-sm text-violet-800"{"文献综述生成"}
                            div class="bg-violet-50 rounded-xl p-3 text-sm text-violet-800"{"数据可视化"} }  @if category=="automation"{
                            div class="bg-amber-50 rounded-xl p-3 text-sm text-amber-800"{"工作流自动化"}
                            div class="bg-amber-50 rounded-xl p-3 text-sm text-amber-800"{"任务调度与执行"}
                            div class="bg-amber-50 rounded-xl p-3 text-sm text-amber-800"{"数据处理管道"}
                            div class="bg-amber-50 rounded-xl p-3 text-sm text-amber-800"{"定时任务管理"} }  @if category=="creative"{
                            div class="bg-pink-50 rounded-xl p-3 text-sm text-pink-800"{"内容创作辅助"}
                            div class="bg-pink-50 rounded-xl p-3 text-sm text-pink-800"{"设计稿生成"}
                            div class="bg-pink-50 rounded-xl p-3 text-sm text-pink-800"{"创意方案构思"}
                            div class="bg-pink-50 rounded-xl p-3 text-sm text-pink-800"{"多媒体处理"} }  @if category=="productivity"{
                            div class="bg-emerald-50 rounded-xl p-3 text-sm text-emerald-800"{"日程管理优化"}
                            div class="bg-emerald-50 rounded-xl p-3 text-sm text-emerald-800"{"邮件自动处理"}
                            div class="bg-emerald-50 rounded-xl p-3 text-sm text-emerald-800"{"会议纪要生成"}
                            div class="bg-emerald-50 rounded-xl p-3 text-sm text-emerald-800"{"知识库构建"} }  @if category=="other"{
                            div class="bg-gray-50 rounded-xl p-3 text-sm text-gray-800"{"AI 能力扩展"}
                            div class="bg-gray-50 rounded-xl p-3 text-sm text-gray-800"{"工具集成对接"}
                            div class="bg-gray-50 rounded-xl p-3 text-sm text-gray-800"{"自定义技能开发"}
                            div class="bg-gray-50 rounded-xl p-3 text-sm text-gray-800"{"工作流优化"} } } }
                div {
                    h3 class="text-base font-bold text-gray-800 mb-3 flex items-center gap-2"{ (icon("rocket","w-4 h-4 text-blue-500")) "快速开始"}
                    div class="bg-gray-900 rounded-xl p-4 text-sm"{
                        code class="text-green-400"{ @if github{
                                span class="text-gray-500"{"# 克隆仓库"}
                                br ; "git clone " (&url)
                                br ;
                                span class="text-gray-500"{"# 进入目录"}
                                br ; "cd " (name)
                                br ;
                                span class="text-gray-500"{"# 查看文档"}
                                br ; "cat README.md"}@else{"访问项目主页了解安装和使用方法"} } } } }    @if !body.is_empty(){
                div class="bg-white rounded-2xl border border-gray-100 shadow-sm p-8"{
                    h2 class="text-xl font-black text-gray-900 mb-6 pb-3 border-b border-gray-100 flex items-center gap-2"{ (icon("book-open","w-5 h-5 text-gray-400")) "原文 README"}
                    div class="skill-content text-gray-600 leading-[1.9] text-[1rem]"{(content::render(body,true))} }}@else{
                div class="bg-white rounded-2xl border border-gray-100 shadow-sm p-12 text-center"{ (icon("globe","w-16 h-16 mx-auto mb-4 text-gray-200"))
                    p class="text-gray-400 mb-4"{"暂无原文内容"}
                    a href=(&url) target="_blank" rel="noopener noreferrer" class="text-blue-500 hover:underline text-sm"{"前往 GitHub 查看完整信息 →"} }} } }
}
