import BuilderForm from '../BuilderForm'
import Studio from '../StudioLayout'
import { studioMeta } from '../studio'

export const metadata = studioMeta('builder')

export default function Builder() {
  return <Studio kind="builder"><BuilderForm /></Studio>
}
