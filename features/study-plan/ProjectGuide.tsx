import type { Ref } from 'react'
import guides from '@/native/assets/project-guides.json'
import course from '@/native/assets/curriculum.json'

const projects = course.catalog.filter(task => Object.hasOwn(guides, task.id))

export function ProjectGuide({ id, focus }: { id: string; focus?: Ref<HTMLParagraphElement> }) {
  if (!Object.hasOwn(guides, id)) return null
  const guide = guides[id as keyof typeof guides]
  return <div data-guide={id}>
    <p tabIndex={-1} ref={focus} data-question>{guide.scenario}</p>
    <p>{guide.lesson}</p>
    <pre>{guide.example}</pre>
    <strong>动手练习</strong>
    <ol>{guide.steps.map(step => <li key={step}>{step}</li>)}</ol>
    {'code' in guide && <details><summary>查看 Java 17 示例 · TimeoutDemo.java</summary><pre>{guide.code}</pre></details>}
    <strong>验收标准</strong><p>{guide.check}</p>
    <strong>面试追问</strong><p>{guide.question}</p>
  </div>
}

export function RecordedProject({ title }: { title: string }) {
  const id = projects.find(task => task.title === title)?.id
  return id ? <ProjectGuide id={id} /> : null
}

export function ProjectLibrary() {
  return <details data-guides>
    <summary>项目实践 · 全部案例</summary>
    {projects.map(task => <details key={task.id} id={task.id}>
      <summary>{task.title}</summary>
      <ProjectGuide id={task.id} />
    </details>)}
  </details>
}
