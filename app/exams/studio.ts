import { meta } from './subjects'

export const studio = {
  essay: {
    name: 'AI 论文诊断室', path: '/exams/essay',
    title: 'AI 论文诊断室｜软考高项论文结构自查与修改建议 - MindStack',
    summary: '免费检查软考信息系统项目管理师论文草稿。识别背景、问题、行动、结果和复盘，提示关键词遗漏和证据缺口。浏览器本地分析，无需上传。',
    preview: '最多 800 字符，展示全文结构统计和前 3 句提示。',
    benefits: ['单稿最多 12000 字符，逐句给出核对提示', '定位长句和证据缺口，比较两版草稿', '下载 TXT 报告，支持打印或另存 PDF'],
    faq: [
      ['怎么看结构统计？', '例如“我组织了评审会”描述了行动。再想一想，是什么异常触发了评审？你们放弃了哪个方案？最后用什么证据确认改进？检查这些环节能帮你找到需要补充的事实。'],
      ['它用的是什么 AI？', '使用少量中文项目管理例句训练的轻量句子分类模型，结合关键词和数字规则。每句只预测一个主要作用，可能误判，尤其是长句和其他领域的文章。关键词未原样出现也不代表跑题。'],
      ['能代替阅卷、查重或润色吗？', '这是一款结构自查工具，不提供分数预测、查重、生成式润色、代写或人工批改。请依据真实项目经历修改。'],
    ],
    price: '9.9', url: 'https://mbd.pub/o/bread/YZaZmZttZQ==',
  },
  builder: {
    name: '自定义题库生成器', path: '/exams/builder',
    title: '自定义题库生成器｜Excel、CSV 转单选刷题网页 - MindStack',
    summary: '免费使用 Excel 复制的表格或 CSV 制作单选练习。下载七列模板，校验答案和重复题目，在浏览器中试做。离线版支持导出独立 HTML 练习文件。',
    preview: '每次最多 5 道单选题，可校验、预览和作答。',
    benefits: ['一次最多生成 500 道四选一单选题', '导出一份独立 HTML，离线打开即可练习', '导出的练习支持自动判分、解析和错题重练'],
    faq: [
      ['如何把 Excel 题库转成练习？', '先下载模板，保留题目、A、B、C、D、答案、解析七列。每题一行，答案填一个字母。可以直接从 Excel 复制表头和数据，也可以另存为 CSV UTF-8 后导入。'],
      ['支持哪些文件？', '支持 UTF-8 编码的 CSV 或制表符分隔文本，每个文件不超过 1.5 MB，每格最多 3000 字符。暂不直接读取 xlsx 文件。请自备题目和解析，工具不自动出题。'],
      ['能用于正式考试吗？', '导出的 HTML 文件内含答案与解析，适合个人复习或课堂自测。请勿用于保密考试，只分发你有权使用的内容。'],
    ],
    price: '19.9', url: 'https://mbd.pub/o/bread/YZaZmZttaA==',
  },
}
export type Kind = keyof typeof studio
export function studioMeta(kind: Kind) {
  const tool = studio[kind]
  const data = meta(tool.title, tool.summary, tool.path)
  const images = [{ url: '/' + kind + '-share.png', width: 1200, height: 630, alt: tool.name }]
  return { ...data, openGraph: { ...data.openGraph, images }, twitter: { ...data.twitter, images } }
}
