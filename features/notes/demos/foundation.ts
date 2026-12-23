import { type Demo, clip, curve, expert, mixture, options, pace, pct, range, sequence, sum } from './model'

export const foundation = {
  shrink:{
    title:'收缩系数与归档 MAE',controls:[range('收缩系数 α',.375,0,1,.005)],
    calculate(a) {
      const loss=(x:number)=>(Math.abs(2-4*x)+Math.abs(1-x)+1+x+.5*x)/4
      return {stats:{'归档 MAE':loss(a).toFixed(4),'相对原始损失的降幅':pct(1-loss(a))},
        plot:{x:'α',y:'MAE',cursor:a,lines:[curve('归档误差',0,1,loss)]},
        caption:'加权中位数是 0.5。论文再乘 0.75，发布系数不超过 0.75。'}
    },
  },
  gradient:{
    title:'真实负荷与上尾尺度学习',controls:[range('实际负荷（MW）',125,90,150)],
    calculate(y) {
      const q=[110,120,130]
      const g=sum(q.map((v,i)=>y===v?0:((y<v?1:0)-[.75,.9,.95][i])*(i+1)))/3
      const b=-.05*g, scale=Math.exp(b)
      return {stats:{平均梯度:g.toFixed(3),更新后参数:b.toFixed(4),尺度变动:pct(scale-1)},
        plot:{x:'上尾分位点序号',y:'MW',lines:[sequence('更新后',q.map(v=>100+scale*(v-100))),sequence('实际负荷',q.map(()=>y)),sequence('原始值',q)]},
        caption:'三个分位水平依次为 0.75、0.90、0.95。观测恰好等于分位数时，该项梯度取零。'}
    },
  },
  losses:{
    title:'专家损失与聚合半径',controls:['慢速','中速','快速'].map((l,i)=>range(l+'专家平均损失',[.3,.2,.1][i],0,1,.01)),
    calculate:(...xs)=>mixture(xs,[1,1.2,1.6],8),
  },
  projection:{
    title:'岭回归投影与残差正交性',controls:[range('岭系数 λ',12,0,48,.5)],
    calculate(l) {
      const b=8/(4+l)
      return {stats:{'投影系数 B':b.toFixed(4),'残差内积 XᵀZ̃':(8-4*b).toFixed(4)},
        plot:{x:'X',y:'Z',lines:[curve('岭回归',-1.2,1.2,x=>b*x),curve('OLS',-1.2,1.2,x=>2*x),
          {label:'样本',dots:true,points:[[-1,-3],[-1,-1],[1,1],[1,3]]}]},
        caption:'B = 8 / (4 + λ)，残差内积等于 λB。将 λ 拖到 0 可恢复正交。'}
    },
  },
  spectrum:{
    title:'样本量与谱方向方差',controls:[range('成熟样本数',100,10,10000,10)],
    calculate:n=>({stats:{'λ = 48 时的相对强度':(48/n).toFixed(4)},
      plot:{x:'特征值 ν',y:'方差缩减因子',lines:[1,12,48].map(l=>curve('λ = '+l,0,2,v=>(v/(v+l/n))**2))},
      caption:'方差因子为 [ν / (ν + λ/N)]²。样本量增加时，三条曲线更接近。'}),
  },
  joint:{
    title:'边际分布与系统风险',controls:[options('成员配对',['模型甲 · 同向','模型乙 · 反向'])],
    calculate:b=>({stats:{两区同时高负荷:b?'0%':'50%',总负荷达到4:b?'0%':'50%'},
      bars:{'总负荷 0（%）':b?0:50,'总负荷 2（%）':b?100:0,'总负荷 4（%）':b?0:50},ceiling:100}),
  },
  scores:{
    title:'真实观测与联合预测评分',controls:[options('区域观测',['(2, 2)','(2, 0)','(1, 1)'])],
    calculate(i) {
      const [x,y]=[[2,2],[2,0],[1,1]][i]
      const es=(v:number)=>(Math.hypot(x,y-v)+Math.hypot(x-2,y-(2-v)))/(2*Math.SQRT2)-.5
      return {stats:{'两模型边际 CRPS':'0.5000','甲 · ES':es(0).toFixed(4),'乙 · ES':es(2).toFixed(4)},
        bars:{'甲 · ES':es(0),'乙 · ES':es(2),'甲 · VS':Math.abs(x-y),'乙 · VS':(Math.sqrt(Math.abs(x-y))-Math.SQRT2)**2},
        caption:'Energy Score 按维度平方根归一化。三种评分均越低越好。'}
    },
  },
  actuator:{
    title:'积分状态与执行器裁剪',controls:[range('内部状态 θ',4,-8,8,.1),range('真实路径得分',60,0,80,.5)],
    calculate(t,z) {
      const radius=(v:number)=>Math.exp(clip(v,-6,4))
      return {stats:{执行器状态:clip(t,-6,4).toFixed(1),半径倍率:radius(t).toFixed(3),路径状态:z>radius(t)?'发生越界':'覆盖成功'},
        plot:{x:'内部状态 θ',y:'半径与得分',cursor:t,lines:[curve('实际半径',-8,8,radius),curve('路径得分',-8,8,()=>z)]},
        caption:'初始半径设为 1。θ 超过 4 时，实际半径固定在 e⁴。'}
    },
  },
  horizon:{
    title:'测试样本量与理论覆盖界',controls:[range('预测起点数量 T',1440,24,8760,24)],
    calculate(t) {
      const d=190/t
      return {stats:{'绝对误差界':(d*100).toFixed(2)+' pp',允许范围:pct(Math.max(0,.9-d))+' – '+pct(Math.min(1,.9+d))},
        plot:{x:'预测起点数量',y:'覆盖率（%）',cursor:t,lines:[curve('下限',24,8760,x=>Math.max(0,90-19000/x)),curve('上限',24,8760,x=>Math.min(100,90+19000/x))]},
        caption:'教学条件下的确定性理论界为 190/T，图中取与 [0%, 100%] 的交集。'}
    },
  },
  forgetting:{
    title:'遗忘因子与有效样本量',controls:[options('遗忘因子',['0.95','0.99','0.995','无遗忘'],1),range('实际成熟样本量',1000,1,3000)],
    calculate(i,n) {
      const f=[.95,.99,.995,1][i]
      const limit=(1+f)/(1-f)
      const effective=(x:number)=>f===1?x:limit*(1-f**x)/(1+f**x)
      return {stats:{有效样本量:effective(n).toFixed(2),渐近上限:f===1?'无上限':limit.toFixed(0)},
        plot:{x:'实际样本量',y:'样本数',cursor:n,lines:[curve('无遗忘',0,3000,x=>x),curve('有效样本',0,3000,effective)]}}
    },
  },
  independent:{
    title:'路径维度与联合覆盖',controls:[range('联合路径维度',192,1,300),range('单坐标覆盖率（%）',90,50,100,.1)],
    calculate:(d,p)=>({stats:{联合覆盖率:((p/100)**d*100).toPrecision(4)+'%'},
      plot:{x:'维度',y:'联合覆盖率（%）',cursor:d,lines:[curve('独立情形',1,300,x=>100*(p/100)**x)]},
      caption:'仅在各坐标独立且覆盖率相同时，联合覆盖率才等于 p 的 D 次方。'}),
  },
  cosine:{
    title:'DCT 截断与低秩重构',controls:[range('保留阶数',3,1,4)],
    calculate(k) {
      const raw=[4,4,0,0]
      const basis=(i:number,j:number)=>j?Math.cos(Math.PI*(i+.5)*j/4)/Math.SQRT2:.5
      const coeff=raw.slice(0,k).map((_,j)=>sum(raw.map((x,i)=>x*basis(i,j))))
      const recon=raw.map((_,i)=>sum(coeff.map((x,j)=>x*basis(i,j))))
      return {stats:{能量保留比例:pct(sum(coeff.map(x=>x*x))/32),保留系数:coeff.map(x=>x.toFixed(3)).join(' · ')},
        plot:{x:'坐标',y:'幅值',lines:[sequence('低秩重构',recon),sequence('原始列',raw)]},
        caption:'重构向量为 '+recon.map(x=>x.toFixed(3)).join('，')+'。能量保留比例不等同于预测信息保留比例。'}
    },
  },
  tails:{
    title:'近期残差如何改变上下尾',controls:[range('1 小时残差',4,-6,6,.1),range('2 小时残差',-2,-6,6,.1)],
    calculate(a,b) {
      const amp=(sign:number)=>(clip(sign*a,0,3)+clip(sign*b,0,3)+Math.max(sign,0))/3
      const u=Math.exp(Math.min(.25,.1*amp(1))),l=Math.exp(Math.min(.25,.1*(amp(-1)+7/6)))
      const base=[-100,-50,0,0,50,100]
      return {stats:{正向幅值:amp(1).toFixed(3),上尾倍率:u.toFixed(4),负向幅值:amp(-1).toFixed(3),下尾倍率:l.toFixed(4)},
        plot:{x:'排序成员',y:'MW',lines:[sequence('调整后',base.map(x=>1000+x*(x<0?l:u))),sequence('原始情景',base.map(x=>1000+x))]},
        caption:'第 3 个残差固定为 1，各残差先裁剪至 [−3, 3]，中心始终为 1,000 MW。'}
    },
  },
  duplicate:{
    title:'重复预更新与半径放大',controls:[expert(2),range('额外在途预更新量 ΔP',140,0,240)],
    calculate(i,p) {
      const radius=(x:number)=>Math.exp(Math.min(4,pace[i]*x))
      return {stats:{内部状态增量:(pace[i]*p).toFixed(3),实际半径倍率:radius(p).toFixed(2)+'×'},
        plot:{x:'额外预更新量',y:'半径倍率',cursor:p,lines:[curve('执行器',0,240,radius)]},
        caption:pace[i]*p>=4?'执行器已达到上限，内部状态仍可继续增加。':'尚未达到裁剪上限。'}
    },
  },
} satisfies Record<string,Demo>
