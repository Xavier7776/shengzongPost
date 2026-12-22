import { describe,expect,it } from 'vitest'
import { arrange, formattedDraft, questionOffset, localLayout, readLayout, sourceLines } from '@/features/notes/text-layout'
import { blank, isDraft } from '@/features/notes/model'
import { pendingFolder, proposalDefense } from '@/features/notes/categories'

describe('pasted notes',()=>{
  it('separates inline defense questions, preserves values and leaves missing answers editable',()=>{
    const lines=sourceLines('开题答辩题目\r\n1. 为什么选它？答：误差 0.25%，p < 0.05。 2. 有哪些不足？')
    expect(lines).toEqual(['开题答辩题目','1. 为什么选它？','答：误差 0.25%，p < 0.05。','2. 有哪些不足？'])
    const plan=localLayout(lines)
    expect(plan.folder).toBe(proposalDefense)
    const view=arrange(lines,plan)
    expect(view.count).toBe(2)
    expect(view.blocks.at(-1)).toEqual({kind:'answer',text:''})
    expect(view.quiz).toEqual([{question:'为什么选它？',answer:'误差 0.25%，p < 0.05。'}])
    expect(isDraft(formattedDraft(plan,view,blank(),false))).toBe(true)
  })
  it('splits adjacent unnumbered questions without inventing an answer',()=>{
    const lines=sourceLines('为什么选择它？如何评价效果？还有哪些不足？')
    const view=arrange(lines,localLayout(lines))
    expect(view.count).toBe(3)
    expect(view.quiz).toHaveLength(0)
  })
  it('accepts structural model labels without copying generated answers',()=>{
    const lines=sourceLines('论文答辩题目\n简述创新点\n第一点是精度提升\n- 减少开销\n谈谈下一步')
    const plan=readLayout(JSON.stringify({title:'标题',folder:'待定',kinds:['title','question','answer','bullet','question'],answer:'编造的数字'}),lines)!
    expect(plan.title).toBe(lines[0])
    expect(plan.folder).toBe(pendingFolder)
    const view=arrange(lines,plan)
    expect(view.quiz).toEqual([{question:'简述创新点',answer:'第一点是精度提升\n减少开销'}])
    const draft=formattedDraft(plan,view,blank(),false)
    expect(JSON.stringify(draft)).not.toContain('编造')
    expect(isDraft(draft)).toBe(true)
  })
  it('rejects a truncated, unsupported or misplaced AI role',()=>{
    for(const kinds of [['question'],['question','html'],['question','title']])
      expect(readLayout(JSON.stringify({title:'结果',folder:'待定',kinds}),['问题','回答'])).toBeNull()
  })
  it('appends without replacing earlier blocks, directory, title or duplicating quizzes',()=>{
    const lines=sourceLines('# 正式答辩\nQ1：怎么做？ A1：先试验。 Q2：做完了吗？')
    const plan=localLayout(lines)
    const view=arrange(lines,plan)
    const base={...blank(),title:'原来的笔记',folder:'其他',quiz:view.quiz,body:{type:'doc',content:[{type:'paragraph',content:[{type:'text',text:'第一段'}]}]}}
    const draft=formattedDraft(plan,view,base,true)
    expect(draft.title).toBe(base.title)
    expect(draft.folder).toBe('其他')
    expect(draft.quiz).toHaveLength(1)
    expect(draft.body.content?.[0]).toEqual(base.body.content[0])
    expect(draft.body.content?.[1].content?.[0].text).toEqual('正式答辩')
    expect(base.body.content).toHaveLength(1)
    const more=arrange(lines,plan,questionOffset(draft.body))
    expect(more.blocks[0].text).toBe('03　怎么做？')
    expect(more.count).toBe(2)
    expect(isDraft(draft)).toBe(true)
  })
  it('preserves code indentation and treats markup as plain text',()=>{
    const lines=sourceLines('Java\n~~~\n    if (a) return "<img>";\n~~~')
    const plan=localLayout(lines)
    const draft=formattedDraft(plan,arrange(lines,plan),blank(),false)
    expect(draft.body.content?.at(-1)?.content?.[0].text).toContain('    if (a) return "<img>";')
    expect(isDraft(draft)).toBe(true)
  })
})
