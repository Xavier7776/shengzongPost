import { notFound } from 'next/navigation'
import Link from 'next/link'
import { ArrowLeft, ArrowUpRight, BookOpenCheck } from 'lucide-react'
import { jsonLdText } from '@/lib/seo'
import { meta, site, subjects, trail } from '../subjects'
import Practice from '../Practice'
import s from '../room.module.css'

export const dynamicParams = false
export const generateStaticParams = () => subjects.map(({ id }) => ({ slug: id }))
type Props = { params: Promise<{ slug: string }> }
async function subject({ params }: Props) {
  const { slug } = await params
  return subjects.find(item => item.id === slug) ?? notFound()
}
export async function generateMetadata(props: Props) {
  const item = await subject(props)
  const name = item.short === item.name ? item.name : item.short + '（' + item.name + '）'
  return meta(name + '免费模拟题与答案解析｜考证练习室',
    '在线试做 ' + item.q.length + ' 道' + item.name + '单选题，练习' + item.topic + '。即时查看答案解析，完成后可单独重练错题。', item.path)
}
export default async function Exam(props: Props) {
  const item = await subject(props)
  const data = {
    '@context': 'https://schema.org', '@type': 'Quiz', name: item.name + '模拟练习',
    url: site + item.path, about: item.topic, inLanguage: 'zh-CN', isAccessibleForFree: true,
  }
  return <div className={s.room} data-practice="">
    <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: jsonLdText([trail(item), data]) }} />
    <div className={s.wrap}>
      <Link className={s.back} href="/exams"><ArrowLeft size={16} aria-hidden />考证练习室</Link>
      <header className={s.intro}>
        <div><h1>{item.name}</h1>
        <p>{item.q.length} 道免费模拟题 · {item.topic}</p></div>
      </header>
      <div className={s.desk}>
        <Practice key={item.id} item={item} />
        <aside className={s.shop}>
          <BookOpenCheck size={26} aria-hidden />
          <h2>{item.short} · 完整版</h2>
          <p>共 {item.full} 题，含本组体验题，另附 Anki 卡片和速查 PDF。</p>
          <a href={item.url} rel="noopener noreferrer sponsored" target="_blank">
            面包多购买　¥{item.price} <ArrowUpRight size={18} aria-hidden />
          </a>
          <small>作者自售 · 新窗口打开，以商品页为准。付款后下载 ZIP，建议在电脑上解压使用。</small>
        </aside>
      </div>
      <div className={s.fine}>
        <p>进度仅保留在当前标签页。模拟题由 AI 辅助编写，非官方真题。考纲以考试机构公布为准。</p>
        <nav aria-label="其他科目">{subjects.filter(t => t.id !== item.id).map(t =>
          <Link key={t.id} href={t.path} prefetch={false}>{t.short}</Link>)}</nav>
      </div>
    </div>
  </div>
}
