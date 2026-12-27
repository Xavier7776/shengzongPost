import { readFileSync, readdirSync } from 'node:fs'
import { resolve } from 'node:path'
import { unzipSync, strFromU8 } from 'fflate'
import { fireEvent, render, screen } from '@testing-library/react'
import { describe, it, expect, vi } from 'vitest'
import PracticeSample from '@/app/exams/training/PracticeSample'
import items from '@/app/exams/training/sample.json'
import { parseTable } from '@/app/exams/table'

describe('Employee training template', () => {
  it('ships only the three approved cases and their importable seven-column worksheet', () => {
    const root = resolve('public/training')
    expect(readdirSync(root).sort()).toEqual(['bookstore-3.zip', 'sample.png', 'template.csv'])
    expect(items.map(item => item.ref)).toEqual(['11', '08', '14'])
    const csv = readFileSync(resolve(root, 'template.csv'), 'utf8')
    const rows = parseTable(csv, 3)
    expect(rows).toEqual(items.map(q => ({
      stem: q.stem, options: q.options, answer: q.answer, why: q.why + '（见第' + q.ref + '条）',
    })))
    const files = unzipSync(new Uint8Array(readFileSync(resolve(root, 'bookstore-3.zip'))))
    expect(Object.keys(files).sort()).toEqual(['01_培训材料.pdf', '02_学员试卷.pdf', '03_讲师解析.pdf', '04_练习.html', '05_题库与出处.xlsx', '06_七列单选题.csv', '07_问卷星导入.txt', '使用说明.txt'])
    expect(parseTable(strFromU8(files['06_七列单选题.csv']), 3)).toEqual(rows)
    const json = strFromU8(files['04_练习.html']).split('id="data">')[1].split('</script>')[0]
    expect(JSON.parse(json).rows).toMatchObject(items)
  })

  it('grades once, lets a learner redo only the miss and resets all three', () => {
    vi.spyOn(window, 'requestAnimationFrame').mockImplementation(() => 0)
    try {
      render(<PracticeSample />)
      const choose = (label: string) => fireEvent.click(screen.getByText(label))
      for (const [i, item] of items.entries()) {
        if (i) choose('下一题')
        expect(screen.getByText(item.stem)).toBeTruthy()
        choose(item.options[i ? 'ABCD'.indexOf(item.answer) : 1])
        expect(screen.getByRole('status').textContent).toContain(item.why)
        expect(screen.getByText(item.options[0]).closest('button')?.disabled).toBe(true)
      }
      expect(screen.getByRole('status').textContent).toContain('2 / 3')
      choose('重练 1 道错题')
      choose(items[0].options[0])
      expect(screen.getByRole('status').textContent).toContain('1 / 1')
      choose('重新做全部')
      expect(screen.getByRole('status').textContent).toBe('')
      expect(screen.getByText('1 / 3')).toBeTruthy()
    } finally {
      vi.restoreAllMocks()
    }
  })
})
