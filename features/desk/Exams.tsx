import { useState } from 'react'
import catalog from '@/app/exams/catalog.json'
import Practice from '@/app/exams/Practice'
import room from '@/app/exams/room.module.css'
import s from './desk.module.css'

export default function Exams() {
  const [index,choose]=useState(0)
  const item=catalog[index]
  return <div className={room.room+' '+s.exams}>
    <label>考试科目 <select value={index} onChange={e=>choose(Number(e.target.value))}>
      {catalog.map((entry,i)=><option key={entry.id} value={i}>{entry.name} · {entry.q.length} 题</option>)}
    </select></label>
    <div className={room.desk}><Practice key={item.id} item={item}/></div>
  </div>
}
