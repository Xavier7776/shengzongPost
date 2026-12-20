import type { Images } from './model'

export async function recognize(images: Images, signal: AbortSignal, progress: (message: string) => void) {
  const { createWorker, OEM, PSM } = await import('tesseract.js')
  signal.throwIfAborted()
  const path = location.origin + '/question-ocr'
  const worker = await createWorker(['chi_sim', 'eng'], OEM.LSTM_ONLY, {
    workerPath: path + '/worker.min.js', corePath: path, langPath: path, workerBlobURL: false,
    errorHandler: () => {}, // Surface errors through the rejected job, never log image data.
  })
  const stop = () => { void worker.terminate() }
  signal.addEventListener('abort', stop, { once: true })
  try {
    signal.throwIfAborted()
    await worker.setParameters({ tessedit_pageseg_mode: PSM.SINGLE_BLOCK })
    const result = { q: '', a: '' }
    let i = 0
    for (const side of ['q', 'a'] as const) {
      for (const url of images[side]) {
        signal.throwIfAborted()
        progress('正在识别图片 ' + (++i) + ' / ' + (images.q.length + images.a.length))
        const img = new Image()
        img.src = url
        await img.decode()
        signal.throwIfAborted()
        const scale = Math.min(2, 2200 / Math.max(img.width, img.height))
        const canvas = document.createElement('canvas')
        canvas.width = Math.round(img.width * scale)
        canvas.height = Math.round(img.height * scale)
        const ctx = canvas.getContext('2d')!
        ctx.fillStyle = 'white'
        ctx.fillRect(0, 0, canvas.width, canvas.height)
        ctx.drawImage(img, 0, 0, canvas.width, canvas.height)
        const { data } = await worker.recognize(canvas)
        const text = data.text.trim().replace(/(?<=\p{Script=Han}) +(?=\p{Script=Han})/gu, '')
        result[side] = [result[side], text].filter(Boolean).join('\n')
      }
    }
    return result
  } finally {
    signal.removeEventListener('abort', stop)
    stop()
  }
}
