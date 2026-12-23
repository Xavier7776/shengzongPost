import type { JSONContent } from '@tiptap/core'
import { clip, range, type Demo, type Series } from './model'

// Each row is a tested setting. Never evaluate text or infer intermediate results.
const decimal = (s:string) => /^-?\d{1,9}(?:\.\d{1,4})?$/.test(s)
const scaled = (n:number) => Math.round(n * 10000)

export function sliderDemo(node:JSONContent):Demo | undefined {
  const content=node.content
  if(node.type!=='blockquote'||!content||content.length<6||content.length>54)return
  const fields:string[][]=[]
  for(const p of content) {
    const t=p.content?.[0]
    if(p.type!=='paragraph'||p.content?.length!==1||t?.type!=='text'||t.marks?.length)return
    const cells=t.text?.split('｜').map(v=>v.trim())
    if(!cells?.every(v=>v.length>0&&v.length<=80&&!/[\r\n]/.test(v)))return
    fields.push(cells)
  }
  const [header,param,series,...data]=fields
  if(header.length!==2||header[0]!=='滑杆图'||param.length!==3||param[0]!=='参数'||!decimal(param[2]))return
  const labels=series.slice(1)
  if(series[0]!=='指标'||labels.length<1||labels.length>3||new Set(labels).size!==labels.length)return
  if(!data.every(row=>row.length===series.length&&row.every(decimal)))return

  const rows=data.map(row=>row.map(Number))
  const initial=Number(param[2]), min=rows[0][0], max=rows[rows.length-1][0]
  const stride=scaled(rows[1][0])-scaled(min)
  if(stride<=0||!rows.some(([x])=>x===initial))return
  if(rows.some(([x],i)=>scaled(x)!==scaled(min)+i*stride))return
  if(!rows.some(row=>labels.some((_,j)=>row[j+1]!==rows[0][j+1])))return

  const lines:Series[]=labels.map((label,j)=>({label,points:rows.map(row=>[row[0],row[j+1]])}))
  const values=rows.flatMap(row=>row.slice(1))
  const floor=Math.min(...values), ceiling=Math.max(...values)
  return {
    title:header[1],
    controls:[range(param[1],initial,min,max,stride/10000)],
    calculate(value) {
      const index=clip(Math.round((scaled(value)-scaled(min))/stride),0,rows.length-1)
      const row=rows[index]
      const stats=Object.fromEntries(labels.map((label,j)=>[label,row[j+1]]))
      return {
        stats,bars:stats,floor,ceiling,
        plot:{x:param[1],y:labels.length===1?labels[0]:'指标值',lines,cursor:row[0]},
      }
    },
  }
}
