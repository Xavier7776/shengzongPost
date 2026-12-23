import type { JSONContent } from '@tiptap/core'
import s from './reader.module.css'

// Editable source stays a regular quote. Never hide unsupported or malformed rows.
export function diagram(node:JSONContent) {
  if(node.type!=='blockquote'||!node.content||node.content.length<3||node.content.length>7)return null
  const lines:string[][]=[]
  for(const p of node.content) {
    const text=p.content?.[0]
    if(p.type!=='paragraph'||p.content?.length!==1||text?.type!=='text'||text.marks?.length)return null
    const pair=text.text?.split('｜').map(s=>s.trim())
    if(pair?.length!==2||!pair.every(Boolean))return null
    lines.push(pair)
  }
  const [[kind,title],...rows]=lines
  if(kind==='流程图' && rows.length<=5)return {kind,title,rows}
  if(kind==='对比图' && rows.every(([,v])=>/^[+-]?\d+(?:\.\d+)?$/.test(v)&&Number.isFinite(Number(v))))return {kind,title,rows}
  return null
}

export function NoteDiagram({data}:{data:NonNullable<ReturnType<typeof diagram>>}) {
  const {kind,title,rows}=data
  const values=rows.map(([,v])=>Number(v))
  const scale=Math.max(...values.map(Math.abs))||1
  const min=Math.min(0,...values)/scale
  const range=(Math.max(0,...values)/scale-min)||1
  const zero=-min/range*100
  return <figure className={s.chart}>
    <figcaption>{title}</figcaption>
    {kind==='流程图'?<ol className={s.steps}>
      {rows.map(([key,value],i)=><li key={i}><b>{i+1}</b><div><strong>{key}</strong>{value}</div></li>)}
    </ol>:rows.map(([key,value],i)=>{
      const width=Math.abs(values[i])/scale/range*100
      const negative=values[i]<0
      return <div className={s.bar} key={i}>
        <span>{key}</span><strong>{value}</strong>
        <div aria-hidden="true">
          <i style={{left:zero+'%'}}/>
          <b data-negative={negative} style={{left:(negative?zero-width:zero)+'%',width:width+'%'}}/>
        </div>
      </div>
    })}
  </figure>
}
