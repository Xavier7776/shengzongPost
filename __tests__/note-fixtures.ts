import { randomUUID } from 'node:crypto'
import { sql } from '@/lib/db/_core'

// Test-only corpus for search, graph, review and backup coverage.
const examples = [
  ['GPIO 的两种输出方式','推挽输出能够主动输出高电平和低电平。开漏输出只能主动拉低线路，释放后需要上拉电阻恢复高电平。','开漏输出为什么不能主动产生高电平？','它只能主动拉低，释放后要依靠外部上拉。'],
  ['I²C 总线的工作原理','I²C 使用 SDA 传输数据、SCL 提供时钟。两条线都使用开漏输出，任一器件拉低时总线就为低电平。','I²C 的两根信号线各有什么作用？','SDA 传输数据，SCL 提供时钟。'],
  ['如何选择上拉电阻','上拉电阻与总线电容一起决定信号的上升速度。电阻过大时上升时间会变长，过小时低电平灌电流会增大。','上拉电阻为什么不能一味减小？','阻值越小，线路被拉低时的灌电流就越大。'],
]
export async function seedExamples(owner:number) {
  if(owner>=0) throw new Error('Visitor space required')
  const items=examples.map(([title,text,question,answer],i)=>({
    id:randomUUID(),title,body:{type:'doc',content:[{type:'paragraph',content:[{type:'text',text}]}]},
    quiz:[{question,answer}],ord:i,
  }))
  await sql`WITH added AS (
    INSERT INTO study_notes(user_id,id,title,folder,body,quiz,updated_at)
    SELECT ${owner},id,title,'示例 · 嵌入式',body,quiz,now()-ord*interval '1 second'
    FROM jsonb_to_recordset(${JSON.stringify(items)}::jsonb) AS s(id uuid,title text,body jsonb,quiz jsonb,ord int)
    RETURNING id,user_id
  )
  INSERT INTO study_note_links(user_id,first_id,second_id)
    SELECT a.user_id,least(a.id,b.id),greatest(a.id,b.id) FROM added a JOIN added b ON a.id<>b.id
    WHERE a.id=${items[1].id}`
}
