import { render, screen, waitFor } from '@testing-library/react'
import { expect, it } from 'vitest'
import QuestionText from '@/features/questions/QuestionText'

it('formats a pasted answer and preserves search hits inside tables and emphasis', () => {
  const text = '## 校准期\n\n**四月**\n\n|月份|条数|\n|---|---:|\n|四月|552|\n\n> 小结\n\n- 供体'
  const { container } = render(<QuestionText text={text} highlight={v => v === '四月' ? <mark>{v}</mark> : v} />)
  expect(screen.getByRole('heading')).toHaveTextContent('校准期')
  expect(container.querySelector('strong mark')).toHaveTextContent('四月')
  expect(container.querySelector('td mark')).toHaveTextContent('四月')
  expect(container.querySelector('blockquote')).toHaveTextContent('小结')
  expect(screen.getByRole('listitem')).toHaveTextContent('供体')
})

it('typesets math from chat and dollar delimiters, leaving fenced code alone', async () => {
  const text = '先看 \\(x_1\\) 和 $x_2$\n\n\\[\n\\boxed{7+3=10}\n\\]\n\n$$x^2$$\n\n```text\n$raw$\n```'
  const { container } = render(<QuestionText text={text} />)
  await waitFor(() => expect(container.querySelectorAll('.katex')).toHaveLength(4), { timeout: 4000 })
  expect(container.querySelectorAll('.katex-display')).toHaveLength(2)
  expect(container.querySelector('pre')).toHaveTextContent('$raw$')
})

it('keeps HTML inert and refuses unsafe links or tracking pixels', () => {
  const text = '<img src=x onerror="alert(1)">\n\n[点这里](javascript:alert) ![示例](https://example.org/a.png)'
  const { container } = render(<QuestionText text={text} />)
  expect(container.querySelector('img, script, a[href^="javascript:"]')).toBeNull()
  expect(screen.getByRole('link')).toHaveTextContent('示例')
})
