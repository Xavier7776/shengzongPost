import type { Entry } from './model'
import type { Edge } from './workspace'

export type Point = { x:number; y:number }
export type Vertex = Point & { key:string; name:string; group:boolean; size:number }
export const folderKey = (name:string) => 'folder:'+name
export function neighbours(edges:Edge[],key:string) {
  return edges.flatMap(e=>e.a===key?[e.b]:e.b===key?[e.a]:[])
}

// Pack folders in rows, then place notes on concentric ellipses around their folder.
// A fixed layout keeps nodes stationary when the user selects or links a note.
export function layout(entries:Entry[],compact=false) {
  const folders = new Map<string,Entry[]>()
  for (const n of entries) {
    if (!folders.has(n.folder)) folders.set(n.folder,[])
    folders.get(n.folder)!.push(n)
  }
  const columns = Math.max(1,Math.ceil(Math.sqrt(folders.size/(compact?3:1))))
  const groups = Array.from(folders,([folder,notes])=>{
    const rings = Math.max(1,Math.ceil((Math.sqrt(1+notes.length)-1)))
    const width = notes.length===1 ? 260 : notes.length===2 ? (compact?372:520) : rings*400+170
    return {folder,notes,width,height:notes.length<=2 ? (compact?228:310) : rings*250+112}
  })
  const nodes = new Map<string,Vertex>()
  const stems:Edge[] = []
  let width=0,height=0
  for (let first=0;first<groups.length;first+=columns) {
    const row=groups.slice(first,first+columns)
    const rowHeight=Math.max(...row.map(g=>g.height))
    const rowWidth=row.reduce((sum,g)=>sum+g.width,0)
    let x=-rowWidth/2
    width=Math.max(width,rowWidth)
    for (const {folder,notes,width:w} of row) {
      const cx=x+w/2, cy=height+rowHeight/2 + (notes.length<=2 ? (compact?50:70):0)
      const hub=folderKey(folder)
      nodes.set(hub,{key:hub,x:cx,y:cy,group:true,name:folder || '未分类',size:notes.length})
      let index=0, ring=1
      while (index<notes.length) {
        const count=Math.min(2*ring+1,notes.length-index)
        for (let j=0;j<count;j++) {
          const n=notes[index++]
          const angle=(j/count)*2*Math.PI -Math.PI/2 + (ring-1)*0.6
          const offsetX=notes.length===2 ? (j ? 1:-1)*(compact?94:152) : Math.cos(angle)*ring*200
          const offsetY=notes.length<=2 ? (compact?-116:-168) : Math.sin(angle)*ring*125
          nodes.set(n.id,{key:n.id,name:n.title || '未命名笔记',group:false,size:0,
            x:cx+offsetX,y:cy+offsetY})
          stems.push({a:hub,b:n.id})
        }
        ring++
      }
      x+=w
    }
    height+=rowHeight
  }
  return {nodes,stems,width:Math.max(1,width),height:Math.max(1,height)}
}
