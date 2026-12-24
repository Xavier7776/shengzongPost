import type { Entry } from './model'

export type Selection=Pick<Entry,'id'|'revision'>
export type Patch=Selection & {tags?:string[];folder?:string}
export type Hit={id:string; excerpt:string; quote?:string}
export const previewBatchSize=24
export type ImportFile={name:string; text:string}
export type MarkdownFile={title:string; text:string}
export const tagName=(s:string)=>s.trim().replace(/^#+/,'').trim().normalize('NFC')
export function tagsOf(input:string[]) {
  const seen=new Set<string>()
  return input.map(tagName).filter(tag=>{
    const key=tag.toLowerCase()
    if(!key || seen.has(key)) return false
    seen.add(key)
    return true
  })
}
export function validTags(value:unknown):value is string[] {
  return Array.isArray(value) && value.length<=32 && value.every(tag=>typeof tag==='string' && tag.length<=32 &&
    tagName(tag)===tag && !/[\0\r\n,，]/.test(tag)) && tagsOf(value).length===value.length
}
export function keywords(query:string) {
  return Array.from(new Set(query.trim().toLowerCase().split(/\s+/).filter(Boolean)))
}
export function matchNote(entry:Entry,text:string,words:string[]) {
  const title=entry.title.toLowerCase()
  const meta=[entry.folder,...entry.tags??[]].join(' ').toLowerCase()
  const body=text.toLowerCase()
  let rank=0,start=-1,quote=''
  for(const word of words) {
    const index=body.indexOf(word)
    if(title.includes(word)) rank+=5
    else if(meta.includes(word)) rank+=3
    else if(index<0) return null
    if(index>=0 && (start<0 || index<start)) {
      start=index
      quote=text.slice(index,index+word.length)
    }
  }
  return {id:entry.id,rank,quote,excerpt:excerpt(text,start)}
}
export function excerpt(text:string,start=-1) {
  const offset=Math.max(0,start-24)
  return (offset?'…':'')+text.slice(offset,offset+126).replace(/\s+/g,' ')+(offset+126<text.length?'…':'')
}
