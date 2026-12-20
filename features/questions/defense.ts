import type { Question } from './model'

export const defenseProject = '论文答辩'

// Early editions were imported together, with month and day but no year.
const edition = /^\*\*第\s*(\d+)\s*期\s*·\s*(?:(\d{4})\s*年\s*)?(\d{1,2})\s*月\s*(\d{1,2})\s*日/
export function defenseDate(item: Question) {
  if (item.project !== defenseProject) return ''
  const match = edition.exec(item.a.slice(0, 80))
  if (match) {
    const [, issue, year = '2026', month, day] = match
    const date = [year, month.padStart(2, '0'), day.padStart(2, '0')].join('-')
    const stamp = Date.parse(date)
    if (Number.isFinite(stamp) && new Date(stamp).toISOString().startsWith(date)) {
      return date + ' · 第 ' + issue.padStart(3, '0') + ' 期'
    }
  }
  return item.createdDay ? item.createdDay + ' · 专项' : ''
}

export function defenseDates(items: Question[]) {
  return Array.from(new Set(items.map(defenseDate).filter(Boolean))).sort().reverse()
}

export function questionLabel(item: Question) {
  return [item.project || '未分项目', item.c, defenseDate(item)].filter(Boolean).join(' · ')
}
