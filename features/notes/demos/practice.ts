import { type Demo, mixture, options, range, score, sequence } from './model'

export const practice = {
  recursive:{
    title:'两轮递推中的矩阵状态',controls:[options('更新阶段',['初始化','第一轮','第二轮'],2)],
    calculate(i) {
      const w=[[[0,0],[0,0]],[[1,2],[0,0]],[[1.4,1.8],[.8,-.4]]][i]
      const p=[[[1,0],[0,1]],[[.5,0],[0,1]],[[.4,-.2],[-.2,.6]]][i]
      return {stats:{'输出第 1 维':(2*w[0][0]+w[1][0]).toFixed(2),'输出第 2 维':(2*w[0][1]+w[1][1]).toFixed(2)},
        matrices:{'权重 W':w,'逆协方差 P':p},caption:'用当前 Wᵀ 乘以新输入 (2, 1)，得到两维预测。'}
    },
  },
  anchor:{
    title:'中位数锚定与观测评分',controls:[range('真实负荷（MW）',100,60,160)],
    calculate(y) {
      const values=[[90,110,130,150],[70,100,100,130],[76,100,100,124]].map(m=>score(m,y).crps)
      return {stats:{'最低 CRPS':Math.min(...values).toFixed(2)+' MW'},
        bars:{经验分布:values[0],仅锚定:values[1],条件尺度:values[2]},
        caption:'得分越低越好。单次观测的结果不能代表测试期的总体性能。'}
    },
  },
  local:{
    title:'全期与局部覆盖率',controls:[options('失败位置',['失败集中','失败分散'])],
    calculate(i) {
      const hits=Array.from({length:20},(_,j)=>(i?[4,14]:[8,9]).includes(j)?0:1)
      const windows=hits.slice(4).map((_,j)=>hits.slice(j,j+5).filter(Boolean).length*20)
      return {stats:{全期覆盖率:'90%','最差 5 步覆盖率':Math.min(...windows)+'%'},
        plot:{x:'窗口起点',y:'覆盖率（%）',bounds:[0,100],lines:[sequence('连续 5 步',windows)]},
        caption:'20 次发报中，第 '+(i?'5、15':'9、10')+' 次失败。分散位置用于演示相同失败总数下的差异。'}
    },
  },
  interval:{
    title:'区间宽度与漏覆盖惩罚',controls:[range('真实负荷（MW）',125,60,150)],
    calculate(y) {
      const a=20+20*Math.max(0,90-y,y-110),b=50+20*Math.max(0,80-y,y-130)
      return {stats:{'区间 A':a===20?'覆盖':'越界','区间 B':b===50?'覆盖':'越界'},
        bars:{'A [90, 110]':a,'B [80, 130]':b},caption:'区间分数 = 区间宽度 + 20 × 越界距离。分数越低越好。'}
    },
  },
  mixed:{
    title:'专家与混合模型的覆盖率',controls:[range('前三个起点的真实路径得分',2.5,1.01,3,.01)],
    calculate(z) {
      const rate=z<=7/3?100:70
      return {stats:{混合半径:'2.3333',混合模型覆盖率:rate+'%'},
        bars:{'单专家（%）':90,'混合模型（%）':rate},ceiling:100,
        caption:'前三个起点轮流由一个专家失败。其余 7 个起点全部覆盖。'}
    },
  },
  temperature:{
    title:'逆温度与专家聚合',controls:[range('聚合逆温度 β',8,0,40,.5)],
    calculate:b=>mixture([.1,.2,.3],[1,1.5,2],b),
  },
  physical:{
    title:'收缩系数与实际预测值',controls:[range('收缩系数 α',.5,0,1,.01)],
    calculate:a=>({stats:{'1 小时预测':(1180+40*a).toFixed(1)+' MW','2 小时预测':(1180+80*a).toFixed(1)+' MW'},
      bars:{'1 小时增量（MW）':40*a,'2 小时增量（MW）':80*a},ceiling:80,
      caption:'冻结骨干预测分别为 1,160 与 1,200 MW。成熟行分别修正 +20 与 −20 MW，再加上收缩后的增量。'}),
  },
  pairing:{
    title:'联合配对与全网负荷',controls:[options('区域配对',['模型甲 · 原始','模型乙 · 交换'])],
    calculate(i) {
      const a=i?[270,300,320,360]:[300,310,310,330],b=a.slice().reverse()
      const ramp=a[3]-a[0]
      return {stats:{'峰值（MW）':[Math.max(...a),Math.max(...b)].join('，'),'3h 爬坡（MW）':[-ramp,ramp].join('，')},
        plot:{x:'提前量（小时）',y:'系统负荷（MW）',bounds:[260,370],lines:[sequence('情景 1',a),sequence('情景 2',b)]}}
    },
  },
  reveal:{
    title:'逐步揭晓预测路径',controls:[range('已揭晓的提前量（小时）',3,1,6)],
    calculate(k) {
      const known=[.4,.8,1.4,.7,1.8,.6].slice(0,k),max=Math.max(...known)
      return {stats:{已知最大得分:max.toFixed(1),联合覆盖:max>1?'已确定失败':'尚未确定'},
        path:known,
        caption:max>1?'第 3 步首次越界，后续得分不会撤销失败。':'尚有未揭晓的观测，暂时无法确认整条路径覆盖成功。'}
    },
  },
  settlement:{
    title:'首次越界与两阶段结算',controls:[range('首次越界相对超幅（%）',30,1,150)],
    calculate(z) {
      const c=.9*(.25+1.25*Math.min(z/100,1)),r=.9-c
      return {stats:{提前反馈:c.toFixed(3),成熟校正:(Math.round((r+Number.EPSILON)*1000)/1000).toFixed(3),净额:'0.900'},
        bars:{'提前反馈 C':c,'成熟校正 R':r,净额:.9},ceiling:1.35,
        caption:z===60?'提前反馈恰好等于完整预算。':z>60?'提前反馈超过预算，成熟时冲销多余部分。':'成熟时需要补充正向反馈。'}
    },
  },
} satisfies Record<string,Demo>
