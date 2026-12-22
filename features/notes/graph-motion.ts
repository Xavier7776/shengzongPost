import type { Point, Vertex } from './graph-layout'
import type { Edge } from './workspace'

type Follower={weight:number;start:Point;relative:Point;velocity:Point;position:Point}
const zero={x:0,y:0}

// Capture the resting layout once per gesture. Direct links pull more strongly than a shared folder.
export function startMotion(key:string,nodes:Map<string,Vertex>,links:Edge[],stems:Edge[],shifts:Map<string,Point>) {
  const root=nodes.get(key)!
  const weights=new Map([[key,1]])
  const arcs=[...links.flatMap(({a,b})=>[[a,b,.52],[b,a,.52]] as const),
    ...stems.flatMap(({a,b})=>[[a,b,.68],[b,a,.35]] as const)]
  for(let hop=0;hop<2;hop++) {
    const previous=new Map(weights)
    for(const [from,to,weight] of arcs) {
      const strength=(previous.get(from)??0)*weight
      if(strength>(weights.get(to)??0))weights.set(to,strength)
    }
  }
  const followers:FollowerMap=new Map()
  for(const [id,weight] of weights) {
    const n=nodes.get(id)
    if(id===key || !n)continue
    followers.set(id,{weight,start:shifts.get(id)??zero,relative:{x:n.x-root.x,y:n.y-root.y},
      velocity:{...zero},position:{...zero}})
  }
  return {key,start:shifts.get(key)??zero,followers,base:shifts,delta:zero}
}
type FollowerMap=Map<string,Follower>
export type Motion=ReturnType<typeof startMotion>

export function stepMotion(motion:Motion,elapsed:number,instant=false) {
  const {key,delta,base,start,followers}=motion
  const next=new Map(base)
  next.set(key,{x:start.x+delta.x,y:start.y+delta.y})
  let active=false
  const dt=Math.min(elapsed,32)/1000
  const steps=Math.max(1,Math.ceil(dt*120))
  const h=dt/steps
  for(const [id,{weight,start,relative,position,velocity}] of followers) {
    // Keep the label clear when the dragged node approaches a neighbour.
    const x=relative.x-delta.x*(1-weight),y=relative.y-delta.y*(1-weight)
    const distance=Math.hypot(x/166,y/94)
    const repel=distance>0 && distance<1 ? 1/distance-1 : 0
    const target={x:delta.x*weight+x*repel,y:delta.y*weight+y*repel}
    if(!distance)target.y+=94
    for(const axis of ['x','y'] as const) {
      for(let i=0;i<steps;i++) {
        velocity[axis]+=((target[axis]-position[axis])*420-34*velocity[axis])*h
        position[axis]+=velocity[axis]*h
      }
      if(instant || (Math.abs(position[axis]-target[axis])<.1 && Math.abs(velocity[axis])<1)) {
        position[axis]=target[axis]
        velocity[axis]=0
      } else active=true
    }
    next.set(id,{x:start.x+position.x,y:start.y+position.y})
  }
  return {next,active}
}
