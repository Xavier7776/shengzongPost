import { digestPattern,format,partSize,type Snapshot,type Counts } from './backup-model'
import { request } from './client'

type Notify=(text:string)=>void
const backupApi='/recovery'
async function release(owner:number,transfer:string) {
  await request(backupApi,{owner,type:'release',transfer}).catch(()=>{})
}
async function checksum(data:string) {
  const buf=await crypto.subtle.digest('SHA-256',new TextEncoder().encode(data))
  return Array.from(new Uint8Array(buf),v=>v.toString(16).padStart(2,'0')).join('')
}
export async function downloadBackup(owner:number,folders:string[],notify:Notify,prior=false) {
  notify('正在生成备份…')
  const {transfer,hash,parts}=await request<Snapshot>(backupApi,{type:'export',owner})
  try {
    if(!parts || parts>1024)throw new Error('备份过大，无法在此浏览器中完成。')
    const data:string[]=[]
    for(let index=0;index<parts;index++){
      notify('正在下载 '+(index+1)+' / '+parts)
      const {chunk}=await request<{chunk:string}>(backupApi,{type:'read',owner,transfer,index})
      data.push(chunk)
    }
    if(await checksum(data.join(''))!==hash)throw new Error('传输校验失败，请重新导出。')
    const created=new Date().toISOString()
    const meta=await checksum(JSON.stringify({format,created,folders,hash}))
    const header=JSON.stringify({format,created,folders,hash,meta}).slice(0,-1)+',"data":\n'
    const file=new Blob([header,...data,'}'],{type:'application/json'})
    if(file.size>partSize*1024)throw new Error('备份超过 409.6 MB，无法在此浏览器中完成。')
    const a=document.createElement('a')
    a.href=URL.createObjectURL(file)
    a.download='知屿-'+(prior?'恢复前备份-':'完整备份-')+created.slice(0,19).replace(/:/g,'-')+'.json'
    a.click()
    setTimeout(()=>URL.revokeObjectURL(a.href),30000)
    return hash
  } finally {await release(owner,transfer)}
}

export async function inspectFile(file:File) {
  const invalid=new Error('请选择知屿导出的完整 JSON 备份。文件不完整或校验未通过。')
  if(file.size>partSize*1024)throw new Error('此文件超过浏览器恢复上限。')
  const value=await file.text()
  const start=value.indexOf('\n')
  if(start<0 || !value.endsWith('}'))throw invalid
  const raw=value.slice(start+1,-1)
  let info
  try {info=JSON.parse(value)}catch {throw invalid}
  if(info?.format!==format || !digestPattern.test(info.hash) || !Array.isArray(info.folders) ||
    !info.folders.every((f:unknown)=>typeof f==='string' && f.length<=60) || await checksum(raw)!==info.hash)throw invalid
  const {created,folders,hash,meta}=info
  if(typeof created!=='string' || !Number.isFinite(Date.parse(created)) ||
    (meta!==undefined && await checksum(JSON.stringify({format,created,folders,hash}))!==meta))throw invalid
  const db=info.data
  if(!db || !['study_notes','study_note_images','study_note_inbox','study_note_versions','study_note_threads'].every(k=>Array.isArray(db[k])))throw invalid
  if(!db.study_notes.every((n:unknown)=>n && typeof n==='object' && 'deleted_at' in n))throw invalid
  const trash=db.study_notes.filter((n:{deleted_at:string|null})=>n.deleted_at!==null).length
  const counts:Counts={notes:db.study_notes.length-trash,trash,images:db.study_note_images.length+db.study_note_inbox.length,
    versions:db.study_note_versions.length,threads:db.study_note_threads.length}
  return {raw,counts,hash:info.hash as string,folders:info.folders as string[],created:new Date(info.created).toLocaleString('zh-CN')}
}

export type Preview=Awaited<ReturnType<typeof inspectFile>>
export async function importBackup(owner:number,file:Preview,previous:string,notify:Notify) {
  const transfer=crypto.randomUUID()
  let parts=0
  try {
    for(let i=0;i<file.raw.length;) {
      let end=Math.min(i+partSize,file.raw.length)
      if(/[\uD800-\uDBFF]/.test(file.raw[end-1]))end--
      notify('上传备份 '+Math.round(100*i/file.raw.length)+'%')
      await request(backupApi,{type:'write',owner,transfer,index:parts++,chunk:file.raw.slice(i,end)})
      i=end
    }
    notify('正在逐张校验原图并恢复数据…')
    await request(backupApi,{type:'replace',owner,transfer,parts,hash:file.hash,previous})
  } finally {await release(owner,transfer)}
}
