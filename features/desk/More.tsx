import { useEffect, useRef, type ReactNode } from 'react'
import { Ellipsis } from 'lucide-react'
import s from './more.module.css'

export default function More({label,children}:{label:string;children:ReactNode}){
  const ref=useRef<HTMLDetailsElement>(null)
  useEffect(()=>{
    function dismiss(event:PointerEvent){
      const el=ref.current
      if(el?.open && !el.contains(event.target as Node))el.open=false
    }
    document.addEventListener('pointerdown',dismiss)
    return ()=>document.removeEventListener('pointerdown',dismiss)
  },[])
  return <details ref={ref} className={s.more}
    onKeyDown={e=>{
      if(e.key==='Escape'){
        e.stopPropagation()
        e.currentTarget.open=false
        e.currentTarget.querySelector('summary')?.focus()
      }
    }}
    onBlur={e=>{if(e.relatedTarget && !e.currentTarget.contains(e.relatedTarget))e.currentTarget.open=false}}>
    <summary title={label} aria-label={label}><Ellipsis/></summary>
    <div onClick={e=>{if((e.target as Element).closest('button') && ref.current)ref.current.open=false}}>
      {children}
    </div>
  </details>
}
