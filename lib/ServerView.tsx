import { TreeView, type ViewProps } from '@/shared/rust/View'
import { server } from './rust'

// Only server components import this module. Pass slots to React locally,
// without serializing the server runtime or its view tree to the browser.
type Props = Pick<ViewProps, 'state' | 'slots'> & {
  view: 'ui.admin' | 'ui.login' | 'ui.home' | 'ui.section' | 'ui.reader' | 'ui.header' | 'ui.adjacent' | 'ui.discussion'
}

export function ServerView(props: Props) {
  return <TreeView {...props} invoke={server} />
}
