import type { Analysis } from './model'

export const java='Java 学习'
export const leetcode='LeetCode 算法学习'
export const experiments='论文实验结果'
export const defense='论文答辩'
export const proposalDefense=defense+' / 开题答辩'
export const finalDefense=defense+' / 正式答辩'
export const pendingFolder='待定'
export const defenseFolders=[proposalDefense,finalDefense]
export const studyFolders=[java,leetcode,experiments,...defenseFolders,pendingFolder]
export const shortFolder=(name:string)=>defenseFolders.includes(name)?name.slice(defense.length+3):name

// Only use the screenshot's own observations, never generated quizzes or the other candidate notes.
export function studyFolder(a:Pick<Analysis,'folder'|'title'|'heading'|'summary'|'points'|'code'>,confidence?:unknown):string {
  if(confidence==='low')return pendingFolder
  const label=a.folder.normalize('NFKC').toLowerCase().replace(/[\s/／·>_-]/g,'')
  const text=[a.title,a.heading,a.summary,...a.points].join('\n').normalize('NFKC').toLowerCase()
  const proposal=/开题(?:报告|答辩)|proposal defen[cs]e/.test(text)
  const final=/(?:正式|毕业|学位|最终|结题)(?:论文|设计)?答辩|final (?:thesis )?defen[cs]e/.test(text)
  if(proposal && final)return pendingFolder
  if(proposal)return proposalDefense
  if(final)return finalDefense
  if(/^(论文答辩)?开题(报告|答辩)?$/.test(label))return proposalDefense
  if(/^(论文答辩)?(正式|毕业|最终|学位|结题)(论文)?答辩$/.test(label))return finalDefense
  if(/答辩|thesis defen[cs]e/.test(text+label))return pendingFolder
  if(/^(论文)?实验(结果|数据|分析)$/.test(label) ||
    /消融实验|ablation study|实验结果.{0,12}(基线|对比|指标)|论文实验结果/.test(text))return experiments
  if(/leetcode|力扣|领扣/.test(text) || /^(leetcode|力扣|领扣)(算法|刷题)?(学习|题解)?$/.test(label))return leetcode
  if(/^(java(学习|基础|编程|开发|进阶|语言)?|jvm|jdk|springboot)$/.test(label) ||
    /\b(java|jvm|jdk|spring boot)\b/.test(text) || /\b(import java\.|public static void main\s*\(\s*String)/.test(a.code))return java
  return pendingFolder
}
