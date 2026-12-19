import { act, fireEvent, render, renderHook } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { appendImages, clipboardImages, useImageInput } from '@/features/questions/images'
import { emptyImages } from '@/features/questions/model'

const file = new File(['image'], 'screenshot.png', { type: 'image/png' })
afterEach(() => vi.unstubAllGlobals())

it('routes drops to the hovered field, and paste to the last active field without consuming text', () => {
  const receive = vi.fn()
  const { rerender } = renderHook(({ enabled }) => useImageInput(enabled, 'a', receive), { initialProps: { enabled: true } })
  const { getByRole } = render(<div data-side="q"><textarea /></div>)
  const transfer = { types: ['Files'], files: [file] }
  expect(fireEvent.drop(getByRole('textbox'), { dataTransfer: transfer })).toBe(false)
  expect(receive).toHaveBeenCalledWith('q', [file])
  expect(fireEvent.paste(document.body, { clipboardData: transfer })).toBe(false)
  expect(receive).toHaveBeenLastCalledWith('a', [file])
  expect(fireEvent.paste(getByRole('textbox'), { clipboardData: { files: [] } })).toBe(true)
  rerender({ enabled: false })
  fireEvent.drop(getByRole('textbox'), { dataTransfer: transfer })
  expect(receive).toHaveBeenCalledTimes(2)
})

it('clears the drag target when a drag leaves the window', () => {
  const { result } = renderHook(() => useImageInput(true, 'q', vi.fn()))
  const transfer = { types: ['Files'], files: [file] }
  act(() => { fireEvent.dragOver(document.body, { dataTransfer: transfer }) })
  expect(result.current).toBe('q')
  act(() => { fireEvent.dragLeave(document.body) })
  expect(result.current).toBeUndefined()
})

it('reads just one image per clipboard item and handles denied clipboard permission', async () => {
  const getType = vi.fn(async () => file)
  const read = vi.fn().mockResolvedValueOnce([{ types: ['text/html', 'image/png', 'image/webp'], getType }])
    .mockRejectedValueOnce(new Error('denied'))
  vi.stubGlobal('navigator', { clipboard: { read } })
  expect(await clipboardImages()).toHaveLength(1)
  expect(getType).toHaveBeenCalledWith('image/png')
  await expect(clipboardImages()).rejects.toThrow('无法读取剪贴板')
})

it('rejects invalid and excessive drops without mutating existing pictures', async () => {
  const images = emptyImages()
  await expect(appendImages(images, 'q', Array(9).fill(file))).rejects.toThrow('最多')
  await expect(appendImages(images, 'a', [new File(['text'], 'data.txt')])).rejects.toThrow('PNG')
  expect(images).toEqual(emptyImages())
})
