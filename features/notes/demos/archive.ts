import { type Demo, type Point, clip, curve, options, pace, pct, range, score, sequence, sum } from './model'

const blocks=[[-1,-2],[-2,-1],[-1,-2],[-2,1],[1,2],[2,-1],[-1,-2],[-2,-1]]
const experts=['慢速','中速','快速']
function cdf(values:number[]):Point[] {
  const points:Point[]=[[60,0]]
  values.forEach((v,i)=>points.push([v,i/values.length],[v,(i+1)/values.length]))
  return [...points,[140,1]]
}
export const archive = {
  serial:{
    title:'时间相关性与有效样本量',controls:[range('相邻损失差相关系数 φ',.8,0,.98,.01)],
    calculate(p) {
      const f=(1+p)/(1-p)
      return {stats:{近似有效样本量:Math.round(10516/f).toLocaleString('en-US'),方差膨胀:f.toFixed(2)+'×',标准误膨胀:Math.sqrt(f).toFixed(2)+'×'},
        bars:{名义样本量:10516,有效样本量:Math.round(10516/f)},ceiling:10516,
        caption:'独立教学假设。按 AR(1) 近似计算 N × (1 − φ)/(1 + φ)，只借用 Weather 的样本数量。'}
    },
  },
  bootstrap:{
    title:'配对时间块 Bootstrap',controls:[0,2,4,6].map((i,j)=>options('第 '+(j+1)+' 块',blocks.map((_,k)=>'B'+(k+1)),i)),
    draw:()=>Array.from({length:4},()=>Math.floor(Math.random()*8)),
    calculate(...indices) {
      const v=indices.flatMap(i=>blocks[i])
      return {stats:{样本均值:(sum(v)/v.length).toFixed(3),抽样顺序:indices.map(i=>'B'+(i+1)).join(' → ')},
        plot:{x:'重采样序号',y:'配对差',bounds:[-2,2],lines:[sequence('抽中序列',v)]},
        caption:'从 8 个候选块中有放回地抽取 4 块。每块保留相邻两项的原始顺序。'}
    },
  },
  cdf:{
    title:'经验 CDF 与真实观测',controls:[range('真实观测（MW）',110,65,135),range('预测分布尺度倍率',1,0,2,.05)],
    calculate(y,k) {
      const members=[-20,-10,10,20].map(v=>100+k*v)
      const {distance,spread,crps}=score(members,y)
      return {stats:{'CRPS（MW）':crps.toFixed(2),平均绝对距离:distance.toFixed(2),离散度扣除项:spread.toFixed(2)},
        plot:{x:'负荷（MW）',y:'累积概率',lines:[{label:'预测 CDF',points:cdf(members)},{label:'观测 CDF',points:cdf([y])}]},
        caption:'预测成员为 '+members.map(x=>x.toFixed(1)).join('、')+' MW。CRPS 等于两条累积分布函数之差的平方积分。'}
    },
  },
  strata:{
    title:'统一半径与分层覆盖',controls:[options('校准方式',['统一半径','分层半径']),
      {...range('统一半径',1.6,.5,2,.01),visible:([mode])=>mode===0},
      {...range('分层目标（%）',90,50,100),visible:([mode])=>mode===1}],
    calculate(i,r,t) {
      const a=i?t/100:r,b=i?2*t/100:r
      return {stats:{'A 半径':a.toFixed(2),'B 半径':b.toFixed(2),总体覆盖率:pct((Math.min(1,a)+b/2)/2,1)},
        bars:{'A 条件覆盖（%）':Math.min(1,a)*100,'B 条件覆盖（%）':b*50},ceiling:100,
        caption:'两类时段等概率出现。A 的得分服从 U(0, 1)，B 服从 U(0, 2)。'}
    },
  },
  upper:{
    title:'单专家物理上界',controls:[range('初始分层半径 q⁰',1.2,.2,3,.05),range('内部积分状态 θ',.2,-1,1,.01),range('联合情景尺度 ρ',1.5,.5,3,.05)],
    calculate(q,t,p) {
      const u=(x:number)=>q*Math.exp(x)*100*p
      return {stats:{'上界（MW）':(1000+u(t)).toFixed(2),'裕度（MW）':u(t).toFixed(2),专家半径:(q*Math.exp(t)).toFixed(4),'复合尺度（MW）':(p*100).toFixed(1)},
        plot:{x:'内部积分状态 θ',y:'上界（MW）',cursor:t,lines:[curve('物理上界',-1,1,x=>1000+u(x)),curve('预测中心',-1,1,()=>1000)]},
        caption:'预测中心为 1,000 MW，固定坐标尺度为 100 MW。上界裕度等于 q⁰ × exp(θ) × 100ρ。'}
    },
  },
  ridge:{
    title:'岭正则化谱收缩',controls:[options('岭系数 λ',['0','1','12','48'],2)],
    calculate(i) {
      const l=[0,1,12,48][i]
      return {stats:{大方向收缩系数:(100/(100+l)).toFixed(4),小方向收缩系数:(1/(1+l)).toFixed(4)},
        bars:{'s = 100（%）':10000/(100+l),'s = 1（%）':100/(1+l)},ceiling:100,
        caption:'保留比例为 s / (s + λ)。相同岭系数下，较小特征值方向被抑制得更多。'}
    },
  },
  cumulative:{
    title:'累计样本量与强岭收缩',controls:[range('累计成熟样本数',100,100,10000,100)],
    calculate:n=>({stats:{'相对强度 λ/N':(48/n).toFixed(4),小方向保留比例:pct(.01/(.01+48/n))},
      bars:{'ν = 1（%）':100/(1+48/n),'ν = 0.01（%）':1/(.01+48/n)},ceiling:100,
      caption:'固定 λ = 48。累计样本增多时，强正则化对两个方向的影响都会减弱。'}),
  },
  conditional:{
    title:'总体校准与条件信息',controls:[options('当前状态',['A · 低负荷','B · 高负荷']),options('预测模型',['忽略运行状态','使用运行状态'],1)],
    calculate(i,j) {
      const lo=10*i,from=j?lo:0,w=j?10:20
      return {stats:{'总体 MACE':0,'90% 区间宽度':.9*w,中位数覆盖频率:pct(clip((from+w/2-lo)/10,0,1),0),'总体期望 CRPS':(w/6).toFixed(4)},
        plot:{x:'负荷',y:'累计概率',lines:[curve('真实条件分布',0,20,x=>clip((x-lo)/10,0,1)),curve('预测分布',0,20,x=>clip((x-from)/w,0,1))]},
        caption:'低、高负荷状态各占一半。使用运行状态时，预测分布与真实条件分布重合。'}
    },
  },
  breach:{
    title:'在途集中越界响应',controls:[range('同时首次越界的路径数',10,0,24)],
    calculate(n) {
      const v=pace.map(g=>Math.exp(g*.9*n))
      return {stats:{当步净更新量:(.9*n).toFixed(2),...Object.fromEntries(v.map((x,i)=>[experts[i]+'半径',x.toFixed(4)+'×']))},
        bars:Object.fromEntries(v.map((x,i)=>[experts[i]+'裕度（MW）',100*x])),ceiling:300,
        caption:'初始半径为 1，每次预更新量为 0.9。实际单坐标上界依次为 '+v.map(x=>(1000+x*100).toFixed(2)).join('、')+' MW。'}
    },
  },
  days:{
    title:'运行时间与覆盖误差界',controls:[range('连续运行天数',60,7,365)],
    calculate:d=>({stats:{发报时数:d*24},bars:Object.fromEntries(pace.map(g=>['γ = '+g+'（pp）',100*(1/g+90)/(24*d)])),
      caption:'教学阈值为 −1、1。确定性误差界超过 100 个百分点时没有实际约束力。'}),
  },
  shock:{
    title:'剩余冲击与适应收益',controls:[range('可预测冲击幅度 a（MW）',6,0,20,.5)],
    calculate:a=>({stats:{修正前MAE:Math.max(4,a).toFixed(1),修正后MAE:'4.0',修正前MSE:16+a*a,修正后MSE:16},
      plot:{x:'冲击幅度（MW）',y:'MAE（MW）',cursor:a,lines:[curve('冻结预测',0,20,x=>Math.max(4,x)),curve('理想修正',0,20,()=>4)]},
      caption:'随机扰动固定为 ±4 MW。冲击幅度不超过 4 时，MSE 可以改善，MAE 不再下降。'}),
  },
  covariance:{
    title:'协方差收缩强度',controls:[range('收缩强度 δ',.25,0,1,.01)],
    calculate(d) {
      const b=2*(1-d),c=d*4/3,a=b+c
      return {stats:{条件数:c?((a+b)/c).toFixed(2):'∞',区域相关系数:(b/a).toFixed(3)},
        matrices:{原始协方差:[[2,2,0],[2,2,0],[0,0,0]],收缩后协方差:[[a,b,0],[b,a,0],[0,0,c]]},
        bars:{'特征值 1':a+b,'特征值 2':c,'特征值 3':c},ceiling:4,
        caption:'向 (4/3)I 收缩。δ = 0 时矩阵奇异，δ = 1 时三个特征值相等。'}
    },
  },
  scaling:{
    title:'动态尺度与初始半径',controls:[options('缩放方式',['校准与测试同步','仅改变测试']),range('形状因子缩放倍率 a',2,.5,3,.05)],
    calculate(i,a) {
      const q=i?1.2:1.2/a,u=100+20*a*q,v=200+60*a*q
      return {stats:{第一坐标尺度:(20*a).toFixed(1),初始半径:q.toFixed(3),路径状态:u>=130&&v>=290?'联合覆盖':'联合越界'},
        bars:{坐标一上界:u,坐标一观测:130,坐标二上界:v,坐标二观测:290},ceiling:420,
        caption:i?'仅测试期放大尺度，物理上界随之改变。':'校准期同步缩放时，初始半径反向补偿，物理上界保持 124 和 272。'}
    },
  },
} satisfies Record<string,Demo>
