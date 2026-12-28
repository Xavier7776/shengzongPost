'use client'

import CursorPreview from './CursorPreview'
import type { CursorEffect } from './cursorTypes'
import Products from './Products'

export default function CursorShop() {
  return <Products<CursorEffect> tab="cursors" preview={item => <CursorPreview effect={item} size={48} />} />
}
