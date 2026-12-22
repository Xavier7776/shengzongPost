// @vitest-environment node
import { createHash } from 'node:crypto'
import { afterEach, expect, it, vi } from 'vitest'
import { downloadBackup, inspectFile, importBackup } from '@/features/notes/backup'
import { partSize } from '@/features/notes/backup-model'

const {request}=vi.hoisted(()=>({request:vi.fn()}))
vi.mock('@/features/notes/client',()=>({request}))
afterEach(()=>{
  vi.useRealTimers()
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

it('downloads a restorable file, validates the header and content and avoids splitting Unicode in transit',async()=>{
  const data=JSON.stringify({study_notes:[{deleted_at:null,title:'原图'}],study_note_images:[{}],study_note_versions:[],
    study_note_inbox:[{}],study_note_threads:[]})
  const position=data.indexOf('原图')
  const raw=data.replace('原图','文'.repeat(partSize-position-1)+'📷原图')
  const hash=createHash('sha256').update(raw).digest('hex')
  const anchor={click:vi.fn(),download:'',href:''}
  vi.useFakeTimers()
  vi.stubGlobal('document',{createElement:()=>anchor})
  const url=vi.spyOn(URL,'createObjectURL').mockReturnValue('blob:local')
  request.mockResolvedValue({ok:true}).mockResolvedValueOnce({hash,transfer:'transfer',parts:2})
    .mockResolvedValueOnce({chunk:raw.slice(0,partSize+1)})
    .mockResolvedValueOnce({chunk:raw.slice(partSize+1)})
  const prior=await downloadBackup(1,['空目录'],vi.fn())
  expect(prior).toBe(hash)
  expect(anchor.click).toHaveBeenCalledOnce()
  const blob=url.mock.calls[0][0]
  if(!(blob instanceof Blob))throw new Error('Missing file')
  const file=new File([blob],anchor.download)
  const preview=await inspectFile(file)
  expect(preview.counts).toMatchObject({notes:1,images:2})
  expect(preview.folders).toEqual(['空目录'])
  const json=await file.text()
  for(const word of ['原图','空目录']){
    await expect(inspectFile(new File([json.replace(word,'破损')],'bad.json'))).rejects.toThrow('校验')
  }
  await importBackup(2,preview,prior,vi.fn())
  const chunks=request.mock.calls.map(call=>call[1]).filter(x=>x.type==='write').map(x=>Buffer.from(x.chunk))
  expect(Buffer.concat(chunks).toString()).toEqual(raw)
  expect(request).toHaveBeenCalledWith('/recovery',expect.objectContaining({type:'replace',hash,parts:2,previous:prior,owner:2}))
})
