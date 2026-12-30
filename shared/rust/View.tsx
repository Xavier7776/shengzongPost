import { createElement, Fragment, type ReactNode } from 'react'
import Link from 'next/link'
import IntentLink from '@/components/ui/IntentLink'
import { web } from './web'

type Tag = 'details' | 'summary' | 'i' | 'em' | 'b' | 'small' | 'time' | 'article' | 'strong' | 'img' | 'section' | 'header' | 'h1' | 'h2' | 'h3' | 'ol' | 'ul' | 'li' | 'a' | 'main' | 'div' | 'nav' | 'p' | 'button' | 'span' | 'link' | 'route'
type Tree = string | { slot: string } | {
  tag: Tag
  props: { key?: string; href?: string; action?: string; className?: string; 'aria-current'?: 'page' }
  children: Tree[]
}
export type ViewProps = {
  view: 'ui.desk' | 'ui.hero' | 'ui.pagination' | 'ui.day' | 'ui.shell' | 'ui.nav' | 'ui.learning' | 'ui.search' | 'ui.results'

  state: unknown
  slots?: Record<string, ReactNode>
  onAction?: (id: string) => void
  onPrepare?: (id: string) => void
}

// Rust owns layout and control state. React supplies existing components, DOM
// refs and event handlers. All visitor-provided strings render as text nodes.
export function View(props: ViewProps) {
  return <TreeView {...props} invoke={web} />
}

export function TreeView({ view, state, slots, onAction, onPrepare, invoke }: Omit<ViewProps, 'view'> & {
  view: string; invoke: typeof web
}) {
  function render(node: Tree, index: number): ReactNode {
    if (typeof node === 'string') return node
    if ('slot' in node) return <Fragment key={node.slot}>{slots?.[node.slot]}</Fragment>
    const { key, action, ...attrs } = node.props
    const id = key ?? attrs.href ?? action ?? ('position-' + index)
    if (node.tag === 'img') return createElement('img', { ...attrs, key: id })
    const children = node.children.map(render)
    const onClick = action && onAction ? () => onAction(action) : undefined
    const prepare = action && onPrepare ? () => onPrepare(action) : undefined
    if (node.tag === 'route' && attrs.href) {
      return <Link key={id} {...attrs} href={attrs.href}>{children}</Link>
    }
    if (node.tag === 'link' && attrs.href) {
      return <IntentLink key={id} {...attrs} href={attrs.href} onClick={onClick}>{children}</IntentLink>
    }
    return createElement(node.tag, { ...attrs, key: id, onClick, onFocus: prepare, onPointerEnter: prepare }, children)
  }
  return invoke<Tree[]>(view, state).map(render)
}
