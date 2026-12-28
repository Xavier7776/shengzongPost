'use client'

import { useState } from 'react'
import { ArrowLeft } from 'lucide-react'
import { Panel } from '@/shared/rust/Panel'
import FrameShop from './FrameShop'
import CursorShop from './CursorShop'

export default function ShopTabs() {
  const [tab, setTab] = useState('frames')
  return <Panel view="ui.shop" state={tab} onAction={setTab} slots={{
    back: <ArrowLeft className="w-3.5 h-3.5" />, frames: <FrameShop />, cursors: <CursorShop />,
  }} />
}
