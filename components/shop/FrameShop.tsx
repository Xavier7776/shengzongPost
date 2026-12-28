'use client'

import Products from './Products'

interface Frame {
  id: number; key: string; name: string; description: string | null
  price: number; rarity: string; css_key: string
}

function FramePreview({ cssKey, rarity, size = 56 }: { cssKey: string; rarity: string; size?: number }) {
  const [c1, c2] = (() => {
    switch (rarity) {
      case 'rare': return ['#60a5fa', '#3b82f6']
      case 'epic': return ['#a78bfa', '#7c3aed']
      case 'legendary': return ['#fbbf24', '#f59e0b']
      default: return ['#94a3b8', '#64748b']
    }
  })()

  const avatar = (
    <div
      className="rounded-full flex items-center justify-center text-white font-black"
      style={{
        width: size, height: size,
        background: `linear-gradient(135deg, ${c1}, ${c2})`,
        fontSize: size * 0.35,
        textShadow: '0 1px 4px rgba(0,0,0,0.3)',
      }}
    >
      ✦
    </div>
  )

  // 渐变包裹型
  if (cssKey === 'rose_gold') {
    return (
      <div className="rounded-full p-1" style={{ background: 'linear-gradient(135deg, #f43f5e, #fbbf24, #f43f5e)' }}>
        {avatar}
      </div>
    )
  }
  if (cssKey === 'aurora') {
    return (
      <div className="rounded-full p-1" style={{ background: 'conic-gradient(#06b6d4, #8b5cf6, #ec4899, #f59e0b, #06b6d4)', animation: 'aurora-spin 3s linear infinite' }}>
        {avatar}
      </div>
    )
  }
  if (cssKey === 'diamond') {
    return (
      <div className="relative">
        <div className="absolute -inset-1.5 rounded-full" style={{ background: 'conic-gradient(#f43f5e, #f59e0b, #10b981, #3b82f6, #8b5cf6, #f43f5e)', animation: 'aurora-spin 2s linear infinite', filter: 'blur(2px)' }} />
        <div className="relative">{avatar}</div>
      </div>
    )
  }

  // box-shadow 型
  const shadowMap: Record<string, string> = {
    golden_ring: '0 0 0 3px #fbbf24, 0 0 0 6px #92400e, 0 0 12px 2px rgba(251,191,36,0.3)',
    neon_blue: '0 0 0 3px #3b82f6, 0 0 16px 4px rgba(59,130,246,0.5)',
    frost: '0 0 0 3px rgba(186,230,253,0.8), 0 0 20px 6px rgba(186,230,253,0.4)',
    flame: '0 0 10px 3px #ef4444, 0 0 20px 6px #f97316, 0 0 30px 8px rgba(239,68,68,0.3)',
  }

  return (
    <div style={{ borderRadius: '50%', boxShadow: shadowMap[cssKey] ?? 'none' }}>
      {avatar}
    </div>
  )
}

export default function FrameShop() {
  return <Products<Frame> tab="frames" preview={item => (
    <FramePreview cssKey={item.css_key} rarity={item.rarity} size={48} />
  )} />
}
