import { describe, expect, it } from 'vitest'
import { proposal, type Candidate } from '@/features/notes/organize'
import { studyFolder, studyFolders } from '@/features/notes/categories'

const input={
  title:'学习材料',folder:'其他',heading:'要点',summary:'课堂资料',points:[],code:'',explanation:'',uncertain:'',quiz:[],
  relation:'new',match:0,confidence:'high',categoryConfidence:'high'
}
function plan(patch:object,choices:Candidate[]=[],pinned:string|null=null) {
  return proposal(JSON.stringify({...input,...patch}),choices,pinned)
}

describe('screenshot destinations',()=>{
  it.each([
    ['Java 集合框架','编程','Java 学习'],
    ['HashMap 扩容','java学习','Java 学习'],
    ['JavaScript 闭包','Web 开发','待定'],
    ['LeetCode 1. Two Sum (Java)','Java 学习','LeetCode 算法学习'],
    ['力扣二叉树题解','Java','LeetCode 算法学习'],
    ['论文消融实验数据','科研','论文实验结果'],
    ['开题报告技术路线','论文答辩','论文答辩 / 开题答辩'],
    ['毕业论文答辩 · 消融实验','论文实验结果','论文答辩 / 正式答辩'],
    ['论文答辩','论文答辩','待定'],
    ['开题答辩与正式答辩对比','论文答辩','待定'],
    ['论文答辩 · 实验结果对比','论文实验结果','待定'],
    ['施工记录','随机目录','待定'],
  ])('routes %s to an allowed destination',(title,folder,expected)=>{
    expect(plan({title,folder})).toMatchObject({action:'new',target:null,analysis:{folder:expected}})
  })
  it('accepts all configured leaf labels and routes low certainty to pending',()=>{
    for(const folder of studyFolders)expect(studyFolder({...input,folder})).toBe(folder)
    expect(plan({folder:'Java 学习',categoryConfidence:'low'})).toMatchObject({action:'new',analysis:{folder:'待定'}})
    expect(plan({relation:'review',confidence:'low'})).toMatchObject({action:'new',analysis:{folder:'待定'}})
    expect(plan({relation:'new',uncertain:'部分内容缺失'})).toMatchObject({action:'new',analysis:{folder:'待定'}})
  })
  it('separates stages even for identical titles and honors a manually pinned destination',()=>{
    const candidate={id:'a',title:input.title,folder:'论文答辩 / 开题答辩',excerpt:'',revision:3}
    const capture={folder:'论文答辩 / 正式答辩'}
    expect(plan(capture,[candidate])).toMatchObject({action:'new',target:null})
    expect(plan({...capture,match:1,relation:'merge'},[candidate])).toMatchObject({action:'review',target:null})
    expect(plan({...capture,match:1,relation:'merge'},[candidate],'a')).toMatchObject({action:'merge',target:'a'})
    expect(plan({folder:candidate.folder,match:1,relation:'merge'},[candidate])).toMatchObject({action:'merge',target:'a'})
  })
})
