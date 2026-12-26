import type { Metadata } from 'next'
import { getSiteUrl } from '@/lib/site-url'
import { breadcrumbs } from '@/lib/seo'
import catalog from './catalog.json'

// Public samples only. The downloadable products are fulfilled on 面包多.
export type Subject = (typeof catalog)[number]
const focus: Record<string, string> = {
  'ruankao-gaoxiang': '项目立项、挣值计算与风险管理',
  'ruankao-zhongxiang': '范围变更、进度控制与采购合同',
  'ruankao-jiagou': '架构风格、质量属性与分布式系统',
  'ruankao-ruanshe': '数据结构、操作系统与设计模式',
  'ncre-python': '字符串、函数作用域与文件读写',
  'jiaozi-zhongxue': '职业理念、教学原则与学习心理',
  pmp: '团队协作、项目决策与商业环境',
  'aws-saa': '云上安全、高可用设计与成本优化',
}
export const subjects = catalog.map(s => ({ ...s, topic: focus[s.id], path: '/exams/' + s.id }))
export const total = catalog.reduce((sum, s) => sum + s.q.length, 0)
export const root = { name: '考证练习室', path: '/exams' }
export const home = { name: '首页', path: '/' }
export const site = getSiteUrl()
export function meta(title: string, description: string, path: string): Metadata {
  const images = [{ url: '/exams-share.png', width: 1200, height: 630, alt: root.name }]
  return {
    title, description, alternates: { canonical: site + path },
    openGraph: { title, description, url: site + path, siteName: 'MindStack', locale: 'zh_CN', type: 'website', images },
    twitter: { card: 'summary_large_image', title, description, images },
  }
}
export function trail(s?: typeof root) {
  return breadcrumbs(s ? [home, root, s] : [home, root])
}
