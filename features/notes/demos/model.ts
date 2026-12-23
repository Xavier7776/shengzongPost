export type Control = {
  label:string; initial:number; min:number; max:number; step:number; choices?:string[]; visible?:(values:number[])=>boolean
}
export type Point = [number,number]
export type Series = {label:string; points:Point[]; dots?:boolean}
export type Result = {
  stats:Record<string,number|string>
  path?:number[]
  bars?:Record<string,number>
  floor?:number
  ceiling?:number
  plot?:{x:string; y:string; lines:Series[]; cursor?:number; bounds?:Point}
  matrices?:Record<string,number[][]>
  caption?:string
}
export type Demo = {
  title:string; controls:Control[]; calculate:(...values:number[])=>Result
  draw?:()=>number[]
}
export const range=(label:string,initial:number,min:number,max:number,step=1):Control=>({label,initial,min,max,step})
export const options=(label:string,choices:string[],initial=0):Control=>({...range(label,initial,0,choices.length-1),choices})
export const pace=[.005,.02,.05]
export const expert=(initial:number)=>options('专家步长',['慢速 0.005','中速 0.02','快速 0.05'],initial)
export const clip=(x:number,min:number,max:number)=>Math.min(max,Math.max(min,x))
export const sum=(xs:number[])=>xs.reduce((a,b)=>a+b,0)
export const pct=(x:number,n=2)=>(100*x).toFixed(n)+'%'
export const curve=(label:string,min:number,max:number,fn:(x:number)=>number):Series=>({
  label, points:Array.from({length:121},(_,i)=>{
    const x=min+(max-min)*i/120
    return [x,fn(x)]
  }),
})
export const sequence=(label:string,values:number[]):Series=>({label,points:values.map((y,i)=>[i+1,y])})
export function score(members:number[],y:number) {
  const distance=sum(members.map(m=>Math.abs(m-y)))/members.length
  const spread=sum(members.map(m=>sum(members.map(v=>Math.abs(m-v)))))/(2*members.length**2)
  return {distance,spread,crps:distance-spread}
}
export function mixture(loss:number[],radii:number[],beta:number):Result {
  const w=loss.map(x=>Math.exp(-beta*x))
  const weights=w.map(x=>x/sum(w))
  return {stats:{'聚合半径':sum(weights.map((x,i)=>x*radii[i])).toFixed(4)},
    bars:Object.fromEntries(weights.map((x,i)=>['专家 '+(i+1)+' · 半径 '+radii[i]+'（%）',100*x])),ceiling:100,
    caption:'权重按 exp(−β × 平均损失) 归一化。损失越低，权重越大。'}
}
