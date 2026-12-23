import { type Demo, type Point, clip, curve, expert, options, pace, pct, range, sequence, sum } from './model'

function correlation(xs:number[],ys:number[]) {
  const center=(v:number[])=>v.map(x=>x-sum(v)/v.length)
  const a=center(xs),b=center(ys)
  const product=(x:number[],y:number[])=>sum(x.map((t,i)=>t*y[i]))
  return product(a,b)/Math.sqrt(product(a,a)*product(b,b))
}
function ranks(xs:number[]) {
  return xs.map(v=>xs.filter(x=>x<v).length+(1+xs.filter(x=>x===v).length)/2)
}

export const statistics = {
  tradeoff:{
    title:'偏差与方差的权衡',controls:[range('估计标准差',.3,0,1,.01),range('保守系数 κ',.75,0,1,.01)],
    calculate(s,k) {
      const bias=(x:number)=>25*(1-x)**2,variance=(x:number)=>100*(s*x)**2
      const risk=(x:number)=>bias(x)+variance(x)
      return {stats:{'最优 κ':(.25/(.25+s*s)).toFixed(3),相对不收缩的风险差:(risk(k)-risk(1)).toFixed(3)},
        plot:{x:'κ',y:'超额风险',cursor:k,lines:[curve('总风险',0,1,risk),curve('平方偏差',0,1,bias),curve('方差',0,1,variance)]},
        caption:'总体最优权重为 0.5，增量能量为 100。风险差为负表示收缩降低了风险。'}
    },
  },
  quantiles:{
    title:'三种分位数约束',controls:[options('约束方式',['直接排序','PAVA','结构锚定'],1)],
    calculate(i) {
      const raw=[80,90,115,105,100,125,140],avg=(115+105+100)/3
      const v=[raw.slice().sort((a,b)=>a-b),[80,90,avg,avg,avg,125,140],[80,90,95,100,105,125,140]][i]
      return {stats:{中位数:v[3].toFixed(2)+' MW',中心偏移:(v[3]-100).toFixed(2)+' MW'},
        plot:{x:'分位点序号',y:'MW',lines:[sequence('约束后',v),sequence('原始交叉值',raw)]},
        caption:'PAVA 合并 115、105 和 100。结构锚定采用另构的示例序列，中心固定为 100 MW。'}
    },
  },
  conformal:{
    title:'校准样本量与共形分位数',controls:[range('校准样本数量',23,1,200),options('名义覆盖率',['80%','90%','95%'],1)],
    calculate(n,i) {
      const p=[80,90,95][i],a=Math.ceil(n*p/100),b=Math.ceil((n+1)*p/100)
      return {stats:{普通最近秩:a,共形位置:b>n?'n + 1（∞）':b},
        bars:{'最近秩覆盖率（%）':100*a/(n+1),'共形覆盖率（%）':100*b/(n+1)},ceiling:100,
        caption:'理论覆盖率使用交换性秩论证。修正位置为 n + 1 时，采用无穷大上界。'}
    },
  },
  shared:{
    title:'不同提前量的共享修正',controls:[range('共享修正量',6,-6,14,.1)],
    calculate(x) {
      const raw=[-2,10,10],v=raw.map(e=>e-x)
      return {stats:{'修正后 MAE':(sum(v.map(Math.abs))/3).toFixed(3),近端绝对误差:Math.abs(v[0]).toFixed(1)},
        plot:{x:'提前量序号',y:'有符号误差',lines:[sequence('修正后',v),sequence('原始误差',raw)]},
        caption:'原始 MAE 为 7.333，近端绝对误差为 2。整体改善时，近端误差仍可能增加。'}
    },
  },
  dependence:{
    title:'重构前后的相关结构',controls:[options('情景来源',['原始供体残差','锚定与尺度调整后'],1)],
    calculate(i) {
      const a=i?[-2.4,-1.6,0,0,2.4,3.6]:[-3,-2,-1,1,2,3]
      const b=i?[-3.6,0,0,-2.4,2.4,1.6]:[-3,-1,1,-2,3,2]
      return {stats:{Pearson:correlation(a,b).toFixed(5),Spearman:correlation(ranks(a),ranks(b)).toFixed(5)},
        plot:{x:'A 偏离',y:'B 偏离',lines:[{label:'六个供体',dots:true,points:a.map((x,j):Point=>[x,b[j]])}]},
        caption:'使用相对预测中心的偏离值。重构时第 3、4 个 A 坐标出现并列，相关系数按平均秩计算。'}
    },
  },
  conflict:{
    title:'路径维度与专家评价冲突',controls:[range('联合路径维度 D',10,1,192)],
    calculate(d) {
      const a=(x:number)=>.1+1.25/x,b=(x:number)=>.3-.25/x
      return {stats:{'A · 越界':a(d).toFixed(4),'B · 覆盖':b(d).toFixed(4)},
        plot:{x:'路径维度',y:'平均损失',cursor:d,lines:[curve('专家 A',1,192,a),curve('专家 B',1,192,b)]},
        caption:d>=8?'A 未覆盖整条路径，平均损失却更低。':'此时 B 同时具有覆盖和平均损失优势。'}
    },
  },
  history:{
    title:'重算历史主干与训练目标',controls:[range('当前矩阵 A',2,-4,8,.1)],
    calculate:a=>({stats:{'归档系数 C':(4/49).toFixed(5),'重构系数 C':((4-a)/49).toFixed(5)},
      bars:{归档剩余误差:4,重构剩余误差:4-a},ceiling:8,
      caption:'历史真实误差固定为 4。使用当前矩阵重算旧预测，会把事后信息带入训练目标。'}),
  },
  clipping:{
    title:'历史梯度与当前裁剪状态',controls:[range('当前参数 β',.15,-.2,.2,.005)],
    calculate(b) {
      const update=(g:number)=>clip(.9925*b-.05*g,-.2,.2)
      const g=-1.8*Math.exp(.2), saturated=Math.abs(2*b)>.25
      return {stats:{使用历史梯度:update(g).toFixed(4),按当前状态裁剪:update(saturated?0:g).toFixed(4)},
        plot:{x:'线性预测子 βx',y:'尺度倍率',cursor:2*b,lines:[curve('执行尺度',-.4,.4,x=>Math.exp(clip(x,-.25,.25))),{label:'历史发报',dots:true,points:[[.2,Math.exp(.2)]]}]},
        caption:saturated?'当前预测子超出裁剪区间。按当前状态判断时只剩权重衰减。':'当前预测子在裁剪区间内，保留历史梯度。'}
    },
  },
  window:{
    title:'局部窗口与理论误差界',controls:[expert(1),range('评价窗口（小时）',1440,24,8736,24)],
    calculate(i,w) {
      const bound=(x:number)=>(2/pace[i]+33.75)*100/x
      return {stats:{原始误差界:bound(w).toFixed(2)+' pp'},
        plot:{x:'窗口长度（小时）',y:'误差界（pp）',cursor:w,lines:[curve('显示上限 100 pp',24,8736,x=>Math.min(100,bound(x)))]},
        caption:'固定教学状态界 K = 1，原始误差界为 (2/γ + 33.75)/W。超过 100 个百分点时没有实际约束力。'}
    },
  },
} satisfies Record<string,Demo>
