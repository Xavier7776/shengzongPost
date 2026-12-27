import Link from 'next/link'
import { ArrowRight, ArrowUpRight, Download, FileSpreadsheet } from 'lucide-react'
import { jsonLdText } from '@/lib/seo'
import { meta, site, trail } from '../subjects'
import { studio } from '../studio'
import { training } from '../training-info'
import PracticeSample from './PracticeSample'
import '../studio.css'
import './training.css'

const description = '免费下载员工培训试题 Excel 模板、学员试卷和讲师解析，含问卷星导入文本。用书店到店自提的 3 道情景题，练习把流程写成有依据的单选题。'
const base = meta('员工培训试题模板下载｜Excel 题库、PDF 试卷与问卷星示例 - MindStack', description, training.path)
const images = [{ url: '/training/sample.png', width: 1200, height: 630, alt: '门店培训题库模板与到店自提三题练习' }]
export const metadata = {
  ...base, openGraph: { ...base.openGraph, images }, twitter: { ...base.twitter, images },
}

export default function Training() {
  const tool = studio.builder
  const lesson = {
    '@context': 'https://schema.org', '@type': 'LearningResource', name: training.name,
    description, inLanguage: 'zh-CN', url: site + training.path,
    learningResourceType: '练习与教学模板', isAccessibleForFree: true,
  }
  return <div className="ms-lab training" data-kind="builder">
    <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: jsonLdText([trail(training), lesson]) }} />
    <div className="ms-inner">
      <Link href="/exams">← 考证练习室</Link>
      <header className="ms-head">
        <div>
          <h1>{training.name}</h1>
          <p>“保留三天”到底算到哪天？试做 3 道书店情景题，再用模板把自己的培训流程改成课后练习。</p>
        </div>
      </header>
      <div className="ms-layout">
        <div>
          <PracticeSample />
          <p className="ms-note">虚构书店案例，AI 辅助编制。答题在本页完成，刷新后进度清空。</p>
        </div>
        <aside>
          <section id="samples" className="ms-info">
            <h2>免费拿走这套样题</h2>
            <p>含 3 题、培训条款、学员卷、讲师解析、Excel 出处表、问卷星导入文本和离线练习网页。</p>
            <a className="ms-main" download="门店培训三题样品.zip" href="/training/bookstore-3.zip"><Download size={18} aria-hidden /> 下载样品包 ZIP</a>
            <a download="培训单选题模板.csv" href="/training/template.csv"><FileSpreadsheet size={17} aria-hidden /> 只下载七列 CSV 模板</a>
          </section>
          <section className="ms-sale">
            <h2>已有题目，想自己出卷？</h2>
            <p>用自定义题库生成器，把七列表格转成可以离线答题的网页。自备题目和解析，工具不会自动出题。</p>
            <Link className="try" href={tool.path}>免费试做最多 5 题 <ArrowRight size={17} aria-hidden /></Link>
            <p>电脑版一次最多 500 题，可导出独立 HTML，支持判分和错题重练。原文摘录需自行写入解析栏。</p>
            <a className="ms-main" href={tool.url} rel="sponsored noopener noreferrer" target="_blank">
              面包多购买工具 ¥{tool.price} <ArrowUpRight size={17} aria-hidden />
            </a>
            <small>作者自售，一次付费。下载 ZIP 后解压，用电脑 Chrome 或 Edge 打开。仅含工具，不含定制出题服务。</small>
          </section>
        </aside>
      </div>
      <section className="ms-faq">
        <h2>怎么把培训材料改成单选题？</h2>
        <h3>先找新人最容易做错的一步</h3>
        <p>把“顾客可以保留几天”换成“8 日下午收到通知，哪天几点前要来取”。在原文里圈出起算日、保留天数和闭店时间。每个错误选项只改变一个条件，讲解时就能看出学员漏看了哪里。</p>
        <h3>怎样编辑 Excel 题库？</h3>
        <p>模板第一行保留题目、A、B、C、D、答案、解析七列，答案填一个大写字母。编辑后从 Excel 连表头复制，或另存为 CSV UTF-8，再到<Link href={tool.path}>自定义题库生成器</Link>导入。暂不直接读取 xlsx。</p>
        <h3>如何将试题导入问卷星？</h3>
        <p>解压后打开 07 号文本，在问卷星的在线考试中选择文本导入。粘贴后逐题检查题目、答案和解析，确认无误再使用。格式可参考<a href="https://www.wjx.cn/Help/Help.aspx?helpid=252" target="_blank" rel="noopener noreferrer">问卷星导入说明</a>。</p>
        <h3>给学员发哪个文件？</h3>
        <p>先发 01 号材料和 02 号试卷。讲解时再发 03 号解析。离线网页和表格内含答案，适合自测，不适合保密考试。只分发你有权使用的内容。</p>
      </section>
    </div>
  </div>
}
