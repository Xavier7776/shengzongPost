import model from './roles.json'

const weights: Record<string, number[]> = model
const names = ['背景', '问题', '行动', '结果', '复盘', '概念']
const advice: Record<string, string> = {
  背景: '写明你的职责、项目范围和一项约束，让读者知道你能决定什么。',
  问题: '指出一处真实偏差，交代发现时间、原因和影响。',
  行动: '补上你比较过的方案、取舍理由及责任人，给出具体交付物。',
  结果: '用同一口径的前后数据或验收记录验证成效，不要编造数字。',
  复盘: '说清还有什么不足，以及下次会提前在哪一步介入。',
  概念: '将定义换成项目现场的一个决定，指出谁在什么约束下做了什么。',
  待核对: '这句话的作用还不明确，试着写出具体对象、动作或结果。',
}
function classify(sentence: string) {
  const s = sentence.replace(/[^\u4e00-\u9fa5]/g, '')
  const seen = new Set<string>()
  const votes = names.map(() => 0)
  for (const length of [2, 3]) {
    for (let i = 0; i + length <= s.length; i++) {
      const part = s.slice(i, i + length)
      if (seen.has(part) || !weights[part]) continue
      seen.add(part)
      weights[part].forEach((value, n) => { votes[n] += value * (length - 1) })
    }
  }
  const max = Math.max(...votes)
  return max < 2 || votes.filter(v => v === max).length > 1 ? '待核对' : names[votes.indexOf(max)]
}

export function diagnose(text: string, topic: string) {
  const lines = text.trim().split(/\n+/).map(p => p.trim()).filter(Boolean)
  const sentences = lines.flatMap((line, i) => line.split(/[。！？；]+/).map(t => t.trim()).filter(Boolean)
    .map(t => {
      const role = classify(t)
      const numeric = /\d+(?:\.\d+)?\s*(?:天|次|人|小时|分钟|万|%|％|秒|个|条|项|元)/.test(t)
      return { text: t, paragraph: i + 1, role, numeric, tip: advice[role] }
    }))
  const roles = names.slice(0, 5).map(role => ({
    role, count: sentences.filter(s => s.role === role).length, tip: advice[role],
  }))
  const keywords = Array.from(new Set(topic.split(/[\s、，,；;]+/).filter(Boolean)))
  const missing = keywords.filter(k => !text.includes(k))
  const count = text.replace(/\s/g, '').length
  const tips = roles.filter(r => !r.count).map(r => r.role + ' · ' + r.tip)
  if (missing.length) tips.unshift('关键词未原样出现 · ' + missing.join('、') + '。如使用近义词，请自行核对是否回应题意。')
  if (sentences.some(s => s.role === '概念')) tips.push('概念 · ' + advice.概念)
  if (!sentences.some(s => s.role === '结果' && s.numeric)) tips.push('证据 · 未识别到含数字单位的结果句，可引用真实的前后指标或验收材料。')
  if (!tips.length) tips.push('串联检查 · 用一句话串起问题、选择和结果，核对每个数字的来源。')
  return { count, paragraphs: lines.length, sentences, roles, tips, missing }
}
export type Report = ReturnType<typeof diagnose>
