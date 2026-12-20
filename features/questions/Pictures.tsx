import { imageUrl } from './client'
import type { Question } from './model'
import s from './bank.module.css'

export default function Pictures({ item, side, zoom, index }: { index?: number; item: Question; side: 'q' | 'a'; zoom: (url: string) => void }) {
  const count = side === 'q' ? item.qCount : item.aCount
  if (!count) return null
  const indices = index === undefined ? Array.from({ length: count }, (_, i) => i) : [index]
  return <div className={s.pics}>
    {indices.map(index => {
      const src = `${imageUrl(item)}&side=${side}&index=${index}`
      return <button key={src} onClick={() => zoom(src)} title="放大图片">
        {/* eslint-disable-next-line @next/next/no-img-element -- the private route needs the session cookie */}
        <img loading="lazy" src={src} alt={`${side === 'q' ? '题目' : '答案'}配图 ${index + 1}`} />
      </button>
    })}
  </div>
}
