import { useEffect, useEffectEvent, useState } from 'react'
import { maxImageChars, maxImages, type Images } from './model'

type Side = keyof Images
function targetSide(target: EventTarget | null, fallback: Side): Side {
  const side = target instanceof Element ? target.closest<HTMLElement>('[data-side]')?.dataset.side : null
  return side === 'q' || side === 'a' ? side : fallback
}

// Only intercept files. Text paste, text selection and links retain their native behavior.
export function useImageInput(enabled: boolean, active: Side, receive: (side: Side, files: File[]) => void) {
  const [over, setOver] = useState<Side>()
  const sideFor = useEffectEvent((target: EventTarget | null) => targetSide(target, active))
  const accept = useEffectEvent(receive)
  useEffect(() => {
    if (!enabled) return
    function drag(event: DragEvent) {
      if (!event.dataTransfer?.types.includes('Files')) return
      event.preventDefault()
      event.dataTransfer.dropEffect = 'copy'
      setOver(sideFor(event.target))
    }
    function leave(event: DragEvent) {
      if (!event.relatedTarget) setOver(undefined)
    }
    function drop(event: DragEvent) {
      setOver(undefined)
      const files = event.dataTransfer?.files
      if (!files?.length) return
      event.preventDefault()
      accept(sideFor(event.target), Array.from(files))
    }
    function paste(event: ClipboardEvent) {
      if (event.defaultPrevented || !event.clipboardData) return
      const files = Array.from(event.clipboardData.files).filter(file => file.type.startsWith('image/'))
      if (!files.length) return
      event.preventDefault()
      accept(sideFor(event.target), files)
    }
    document.addEventListener('dragover', drag)
    document.addEventListener('dragleave', leave)
    document.addEventListener('drop', drop)
    document.addEventListener('paste', paste)
    return () => {
      document.removeEventListener('dragover', drag)
      document.removeEventListener('dragleave', leave)
      document.removeEventListener('drop', drop)
      document.removeEventListener('paste', paste)
    }
  }, [enabled])
  return enabled ? over : undefined
}

export async function clipboardImages() {
  const result: File[] = []
  try {
    for (const item of await navigator.clipboard.read()) {
      const type = item.types.find(t => ['image/png', 'image/jpeg', 'image/webp'].includes(t))
      if (type) result.push(new File([await item.getType(type)], 'clipboard', { type }))
    }
  } catch {
    throw new Error('无法读取剪贴板。请在输入框按 Ctrl / ⌘ + V，或长按选择粘贴。')
  }
  if (!result.length) throw new Error('剪贴板里没有图片，请先复制图片或截图。')
  return result
}

async function prepareImage(file: File) {
  if (!/^image\/(png|jpeg|webp)$/.test(file.type) || file.size > 15 * 1024 * 1024)
    throw new Error('请选择 15 MB 以内的 PNG、JPEG 或 WebP 图片。')
  const source = await createImageBitmap(file)
  try {
    const canvas = document.createElement('canvas')
    const scale = Math.min(1, 2000 / Math.max(source.width, source.height))
    canvas.width = Math.max(1, Math.round(source.width * scale))
    canvas.height = Math.max(1, Math.round(source.height * scale))
    const ctx = canvas.getContext('2d')
    if (!ctx) throw new Error('浏览器无法处理图片。')
    ctx.drawImage(source, 0, 0, canvas.width, canvas.height)
    return canvas.toDataURL('image/webp', 0.88)
  } finally { source.close() }
}

export async function appendImages(images: Images, side: Side, files: File[]): Promise<Images> {
  const all = [...images.q, ...images.a]
  if (files.length + all.length > maxImages) throw new Error('每道题最多插入 8 张图片。')
  const added: string[] = []
  let size = all.reduce((sum, img) => sum + img.length, 0)
  for (const file of files) {
    const image = await prepareImage(file)
    size += image.length
    if (size > maxImageChars) throw new Error('图片总量超过限制，请减少图片或裁剪后重试。')
    added.push(image)
  }
  return { ...images, [side]: [...images[side], ...added] }
}
