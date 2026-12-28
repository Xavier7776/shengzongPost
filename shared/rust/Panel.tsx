import { TreeView, type ViewProps } from './View'
import { panels } from './panels'

type Props = Omit<ViewProps, 'view'> & {
  view: 'ui.notifications' | 'ui.shop' | 'ui.products' | 'ui.discovery' | 'ui.gallery'
}

export function Panel(props: Props) {
  return <TreeView {...props} invoke={panels} />
}
