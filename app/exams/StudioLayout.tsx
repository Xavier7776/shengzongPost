import type { ReactNode } from 'react'
import Link from 'next/link'
import { jsonLdText } from '@/lib/seo'
import { site, trail } from './subjects'
import { type Kind, studio } from './studio'
import { StudioHeader } from './StudioHeader'
import { training } from './training-info'
import './studio.css'

export default function Studio({ kind, children }: { kind: Kind; children: ReactNode }) {
  const builder = kind === 'builder'
  const tool = studio[kind]
  const other = builder ? studio.essay : studio.builder
  const structured = {
    '@context': 'https://schema.org', '@type': 'WebApplication', name: tool.name,
    url: site + tool.path, inLanguage: 'zh-CN', description: tool.summary,
    applicationCategory: 'EducationalApplication', operatingSystem: 'Web', isAccessibleForFree: true,
    featureList: tool.preview,
  }
  return <div className="ms-lab" data-kind={kind}>
    <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: jsonLdText([trail(tool), structured]) }} />
    <div className="ms-inner">
      <Link href="/exams">← 考证练习室</Link>
      <StudioHeader builder={builder} />
      <div className="ms-layout">
        <div>
          {children}
          <p className="ms-note">免费体验 · {tool.preview}输入内容在当前浏览器处理，不上传原文。刷新或离开前请保存自己的原稿。</p>
        </div>
        <aside>
          {tool.url && <section className="ms-sale">
            <span className="ms-over">OFFLINE EDITION</span>
            <h2>电脑离线完整版</h2>
            <p>一次购买，无需订阅或 API 密钥。</p>
            <ul>{tool.benefits.map(b => <li key={b}>{b}</li>)}</ul>
            <a className="ms-main" rel="noopener noreferrer sponsored" target="_blank" href={tool.url}>面包多购买　¥{tool.price} ↗</a>
            <small>作者自售 · 新窗口打开，以商品页为准。付款后下载 ZIP，完整解压，用电脑 Chrome 或 Edge 打开 index.html。</small>
          </section>}
          <section className="ms-info">
            <h2>{builder ? '题目从哪里来？' : '先试一段，再读报告'}</h2>
            <p>{builder ? '用自己的题目和解析，或点「填入示例」先试做 3 道挣值计算题。仅支持单选。' : '点「填入示例」，看看缺少复盘的草稿会得到什么提示。轻量分类模型可能误判，不能用于评分或查重。'}</p>
            {builder && <><Link href={training.path}>下载员工培训试题模板 →</Link><br /></>}
            <Link href={other.path}>{other.name} →</Link><br />
            <Link href="/exams/ruankao-gaoxiang">软考高项模拟练习 →</Link>
          </section>
        </aside>
      </div>
      <section className="ms-faq">
        <h2>使用说明</h2>
        {tool.faq.map(([q, a]) => <div key={q}><h3>{q}</h3><p>{a}</p></div>)}
      </section>
    </div>
  </div>
}
