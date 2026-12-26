import { describe, expect, it } from 'vitest'
import { diagnose } from '@/app/exams/analysis'
import { studio } from '@/app/exams/studio'
import { example, parseTable } from '@/app/exams/table'

describe('study tools', () => {
  it('pairs each offline edition with its published price and storefront', () => {
    expect(studio.essay).toMatchObject({ price: '9.9', url: 'https://mbd.pub/o/bread/YZaZmZttZQ==' })
    expect(studio.builder).toMatchObject({ price: '19.9', url: 'https://mbd.pub/o/bread/YZaZmZttaA==' })
  })
  const csv = example.map(row => row.join(',')).join('\r\n')
  it('reads spreadsheet paste, UTF-8 BOM and CSV with quoted newlines', () => {
    const tsv = example.map(row => row.join('\t')).join('\n')
    expect(parseTable('\uFEFF' + csv, 5)).toEqual(parseTable(tsv, 5))
    const raw = example[0].join(',') + '\n"题目,\n""示例""",1,2,3,4,b,说明'
    expect(parseTable(raw, 5)[0]).toMatchObject({ answer: 'B', stem: '题目,\n"示例"' })
  })
  it('reports invalid rows and enforces free size', () => {
    expect(() => parseTable(csv, 2)).toThrow(/最多/)
    expect(() => parseTable(csv + '\n' + example[1].join(','), 5)).toThrow(/重复/)
    expect(() => parseTable(csv.replace(',B,挣值', ',AB,挣值'), 5)).toThrow(/第 2 行/)
    expect(() => parseTable(csv + '\n"broken', 5)).toThrow(/引号/)
  })
  it('identifies evidence and missing reflection without inventing scores', () => {
    const r = diagnose('我组织团队召开评审会。\n复测显示缺陷数量从 23 条降至 2 条。', '缺陷、风险')
    expect(r.sentences.map(s => s.role)).toEqual(['行动', '结果'])
    expect(r.missing).toEqual(['风险'])
    expect(r.tips.some(t => t.includes('复盘'))).toBe(true)
    expect(r).not.toHaveProperty('score')
  })
  it('marks unfamiliar content as uncertain', () => {
    expect(diagnose('窗外落叶缤纷。', '').sentences[0].role).toBe('待核对')
  })
})
