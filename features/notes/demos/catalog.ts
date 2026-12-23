import type { JSONContent } from '@tiptap/core'
import { plain } from '../organize'
import { foundation } from './foundation'
import { practice } from './practice'
import { statistics } from './statistics'
import { sliderDemo } from './slider'
import { archive } from './archive'
import type { Demo } from './model'

export const demos={...foundation,...practice,...statistics,...archive}
type Key=keyof typeof demos
// Importers preserved earlier cards as multiple paragraphs, later cards as one quote.
// Match both boundaries, never execute content or use note IDs, and retain the source.
const cards:[Key,string,string][]=[
  ['shrink','改变收缩系数，观察归档MAE','允许探索0至1'],
  ['gradient','真实值变化如何影响尺度学习','红色虚线为实际负荷'],
  ['losses','专家表现变化后的动态聚合','假设三个当前半径固定'],
  ['projection','岭系数怎样影响残差化','独立教学样本。正则化越强'],
  ['projection','岭正则化如何影响正交性','蓝线为岭回归拟合'],
  ['spectrum','成熟样本数','纵轴为谱方向方差'],
  ['joint','模型甲 模型乙','系统总负荷的概率分布'],
  ['scores','改变真实观测，重新评价模型','所有评分均越低越好'],
  ['actuator','内部积分状态','当前执行器尚未'],
  ['actuator','内部状态增长能否消除越界','蓝线为实际半径'],
  ['horizon','测试起点数量 T','确定性理论允许范围'],
  ['horizon','测试样本数与理论覆盖误差','理论允许范围，'],
  ['forgetting','遗忘因子与有效样本量','灰色虚线为无遗忘'],
  ['independent','边际覆盖率与路径维度','本演示仅用于解释独立事件'],
  ['cosine','保留不同DCT阶数的效果','独立教学算例。能量保留比例'],
  ['tails','近期误差如何改变上下尾','本例参数为便于教学'],
  ['duplicate','重复预更新如何放大预测半径','独立教学演示，并非完整'],
  ['recursive','查看两轮递推后的矩阵状态','每轮继承前一轮'],
  ['anchor','真实值变化时，中位数锚定','单次观测评分'],
  ['local','全期覆盖相同，局部覆盖不同','正式论文使用72小时'],
  ['interval','改变真实观测，比较两个区间','模型B评分更低'],
  ['mixed','专家覆盖率不变，混合覆盖率','其余7个起点'],
  ['temperature','逆温度对专家聚合','逆温度增大不等于'],
  ['physical','调整收缩系数，观察实际预测值','教学假设：其他矩阵'],
  ['pairing','改变联合成员配对','所有逐坐标边际分布'],
  ['reveal','逐步揭晓预测路径','首次越界已经发生'],
  ['settlement','首次越界幅值与两阶段结算','当前属于部分提前支付'],
  ['tradeoff','收缩系数与偏差','图中总超额风险'],
  ['quantiles','比较三种分位数约束','灰色虚线为原始交叉分位数'],
  ['conformal','校准样本量如何影响共形分位数','只在经典交换性秩论证'],
  ['shared','共享误差修正如何影响不同提前量','独立教学算例。共享平方损失'],
  ['dependence','原始残差与重构后残差','图中使用相对预测中心'],
  ['conflict','路径维度与专家评价冲突','独立教学反例。只改变路径维度'],
  ['history','重新计算历史主干','独立教学假设：暂时保持'],
  ['clipping','历史梯度与当前裁剪状态','单坐标教学演示'],
  ['window','局部窗口长度与理论误差','这是补充推导的确定性'],
  ['cdf','经验CDF与真实观测CDF','独立教学演示。阴影区域'],
  ['strata','统一半径 分层半径','绿色为覆盖区域'],
  ['conditional','总体校准相同，条件信息不同','总体期望CRPS'],
  ['shock','剩余可预测冲击越小','当冲击幅度不超过4'],
  ['covariance','协方差收缩强度','增大收缩强度能够'],
  ['scaling','动态尺度与初始半径的关系','切换两种缩放模式'],
]
const quotes:[Key,string][]=[
  ['serial','相邻损失差相关系数'],['bootstrap','候选连续时间块'],
  ['upper','单专家物理上界演算'],['ridge','岭正则化谱收缩交互演示'],
  ['cumulative','累计样本量对强岭收缩'],['breach','在途集中越界响应演示'],
  ['days','运行时间与覆盖误差界'],
]
export type Segment={nodes:JSONContent[];demo?:Demo}
export function segments(nodes:JSONContent[]) {
  const out:Segment[]=[]
  const lines=nodes.map(n=>plain(n).trim().replace(/\s+/g,' '))
  let from=0
  for(let i=0;i<nodes.length;i++){
    const slider=sliderDemo(nodes[i])
    if(slider){
      if(i>from)out.push({nodes:nodes.slice(from,i)})
      out.push({demo:slider,nodes:[nodes[i]]})
      from=i+1
      continue
    }
    const text=lines[i].replace(/^(?:（4）)?交互演示：/,'')
    let last=i
    let key:Key|undefined
    if(nodes[i].type==='blockquote' && text.startsWith('演示 · 原始参数快照 ')){
      key=quotes.find(([,label])=>text.startsWith('演示 · 原始参数快照 '+label))?.[0]
    }else{
      const card=cards.find(([,label])=>text.startsWith(label))
      if(!card)continue
      const end=lines.slice(i+1,i+41).findIndex(line=>line.startsWith(card[2]))
      if(end<0)continue
      last=i+1+end
      key=card[0]
    }
    if(!key)continue
    if(i>from)out.push({nodes:nodes.slice(from,i)})
    out.push({demo:demos[key],nodes:nodes.slice(i,last+1)})
    from=last+1
    i=last
  }
  if(from<nodes.length)out.push({nodes:nodes.slice(from)})
  return out
}
