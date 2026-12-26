export type Question = { stem: string; options: string[]; answer: string; why: string }
export const header = ['题目', 'A', 'B', 'C', 'D', '答案', '解析']
export const example = [
  header,
  ['计划完成 10 万元，实际完成工作的预算是 6 万元。挣值是多少？', '4 万', '6 万', '10 万', '16 万', 'B', '挣值看已完成工作的预算价值。'],
  ['EV = 6，AC = 8，成本偏差 CV 是多少？', '-2', '2', '0.75', '14', 'A', 'CV = EV − AC = −2，说明超支。'],
  ['成本绩效指数 CPI 的公式是哪一个？', 'AC / EV', 'EV − AC', 'EV / AC', 'EV / PV', 'C', 'CPI 用挣值除以实际成本。'],
]
export function parseTable(raw: string, max: number): Question[] {
  if (raw.length > 1500000) throw Error('内容过大，请拆为多个题库。')
  const source = raw.replace(/^\uFEFF/, '').replace(/\r\n?/g, '\n').trimEnd()
  const sep = source.split('\n', 1)[0].includes('\t') ? '\t' : ','
  const rows: string[][] = []
  let row: string[] = [], value = '', quoted = false, closed = false
  for (let i = 0; i <= source.length; i++) {
    const ch = source[i] ?? '\n'
    if (quoted) {
      if (ch !== '"') value += ch
      else if (source[i + 1] === '"') { value += '"'; i++ }
      else { quoted = false; closed = true }
    } else if (ch === sep || ch === '\n') {
      row.push(value.trim())
      value = ''
      closed = false
      if (row.length > 7) throw Error('第 ' + (rows.length + 1) + ' 行列数过多，请检查逗号和引号。')
      if (ch === '\n') {
        if (row.some(Boolean)) rows.push(row)
        if (rows.length > max + 1) throw Error('当前版本一次最多 ' + max + ' 题，请分批生成。')
        row = []
      }
    } else if (closed) throw Error('引号后的内容格式有误，请重新另存为 CSV UTF-8。')
    else if (ch === '"' && !value) quoted = true
    else value += ch
  }
  if (quoted) throw Error('存在未闭合的双引号，请检查表格。')
  if (rows[0]?.join('|') !== header.join('|')) throw Error('请保留模板首行，按题目、A、B、C、D、答案、解析排列。')
  if (rows.length < 2) throw Error('请在表头下至少添加一道题。')
  const seen = new Set<string>()
  return rows.slice(1).map((r, i) => {
    const prefix = '第 ' + (i + 2) + ' 行'
    if (r.length !== 7 || r.some(t => !t)) throw Error(prefix + '有空白或缺列，请完整填写七列。')
    if (r.some(t => t.length > 3000)) throw Error(prefix + '单元格超过 3000 字，请缩短。')
    if (seen.has(r[0])) throw Error(prefix + '题目重复，请删除或修改。')
    seen.add(r[0])
    if (new Set(r.slice(1, 5)).size !== 4) throw Error(prefix + '存在相同选项。')
    if (!/^[a-d]$/i.test(r[5])) throw Error(prefix + '答案应为 A、B、C 或 D。')
    return { stem: r[0], options: r.slice(1, 5), answer: r[5].toUpperCase(), why: r[6] }
  })
}
export function saveFile(name: string, data: string, mime: string) {
  const url = URL.createObjectURL(new Blob([data], { type: mime }))
  const a = document.createElement('a')
  a.download = name
  a.href = url
  a.click()
  setTimeout(() => URL.revokeObjectURL(url), 5000)
}
