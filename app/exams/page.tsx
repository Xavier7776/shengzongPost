import Link from 'next/link'
import { ArrowUpRight, ArrowRight, BriefcaseBusiness, Layers, Cloud, Network, CodeXml, Terminal, GraduationCap, GanttChart } from 'lucide-react'
import { jsonLdText } from '@/lib/seo'
import { meta, root, site, subjects, total, trail } from './subjects'
import { studio } from './studio'
import { training } from './training-info'
import s from './room.module.css'

const icons = [GanttChart, Network, Layers, CodeXml, Terminal, GraduationCap, BriefcaseBusiness, Cloud]
const description = '免费在线练习软考高项、中项、系统架构设计师、软件设计师、计算机二级 Python、中学教资、PMP 和 AWS SAA。选完即看解析，做完可重练错题。'
export const metadata = meta('考证练习室｜软考、计算机二级、教资、PMP 与 AWS 免费刷题 - MindStack', description, root.path)

export default function Exams() {
  const collection = {
    '@context': 'https://schema.org', '@type': 'CollectionPage',
    name: root.name, url: site + root.path, description, inLanguage: 'zh-CN',
    mainEntity: {
      '@type': 'ItemList',
      itemListElement: [...Object.values(studio), training, ...subjects].map((item, i) => ({
        '@type': 'ListItem', position: i + 1, name: item.name, url: site + item.path,
      })),
    },
  }
  return <div className={s.room}>
    <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: jsonLdText([trail(), collection]) }} />
    <div className={s.wrap}>
      <header className={s.cover}>
        <div>
          <span className={s.kicker}>MINDSTACK　/　STUDY LAB</span>
          <h1>考证练习室</h1>
          <p>选一科，做一组。每题都有解析，错题可以单独重练。</p>
          <div className={s.stats}>{subjects.length} 个科目　 /　 {total} 道体验题　 /　 免登录</div>
        </div>
        <div className={s.art} aria-hidden="true" />
      </header>
      <nav aria-label="备考工具" className={s.serviceLinks}>
        {Object.values(studio).map(tool => <Link href={tool.path} key={tool.path}>
          <div><strong>{tool.name}</strong>
            <span>{tool === studio.essay ? '找出项目草稿缺少的环节' : '把 Excel 表格变成单选练习'}</span>
          </div>
          <ArrowRight size={20} aria-hidden />
        </Link>)}
      </nav>
      <Link className={s.training} href={training.path}>
        <span>员工培训试题模板 · 试做 3 题，免费下载 Excel 和学员试卷</span>
        <ArrowRight size={18} aria-hidden />
      </Link>
      <div className={s.heading}><h2>今天练哪一科？</h2><span>单选题 · 不限时</span></div>
      <ul className={s.grid}>
        {subjects.map((item, i) => {
          const Icon = icons[i]
          return <li className={s.card} key={item.id}>
            <Link href={item.path} prefetch={false} className={s.start}>
              <div className={s.line}><span className={s.icon}><Icon size={24} aria-hidden /></span>
                <span className={s.count}>{item.q.length} 题</span></div>
              <h3>{item.short}</h3><span>{item.name}</span>
              <p>{item.topic}</p>
              <strong>免费试做 <ArrowRight size={17} aria-hidden /></strong>
            </Link>
            <a className={s.buy} href={item.url} rel="noopener noreferrer sponsored" target="_blank" aria-label={item.name + '，面包多购买完整版，' + item.price + ' 元，新窗口打开'}>
              <span>完整版 · {item.full} 题</span><b>¥{item.price} <ArrowUpRight size={15} aria-hidden /></b>
            </a>
          </li>
        })}
      </ul>
      <section className={s.fine}>
        <h2>练习和下载说明</h2>
        <p>体验题可直接在网页作答，进度仅保留在当前标签页。题目为 AI 辅助编写的模拟练习，非官方真题，考纲以考试机构公布为准。</p>
        <p>完整版为本站作者的付费数字资料，含体验题。点价格在新窗口打开面包多，核对科目和实际售价后购买。付款后在商品页下载 ZIP，建议在电脑上解压后使用离线刷题器。</p>
      </section>
    </div>
  </div>
}
