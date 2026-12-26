import EssayForm from '../EssayForm'
import Studio from '../StudioLayout'
import { studioMeta } from '../studio'

export const metadata = studioMeta('essay')

export default function Essay() {
  return <Studio kind="essay"><EssayForm /></Studio>
}
