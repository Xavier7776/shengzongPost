import { useRef, type ComponentPropsWithRef, type MouseEvent } from 'react'

type Props = ComponentPropsWithRef<'dialog'> & { dismiss?:()=>void; busy?:boolean }

function outside(e:MouseEvent<HTMLDialogElement>) {
  if(e.target!==e.currentTarget)return false
  const rect=e.currentTarget.getBoundingClientRect()
  return e.clientX<rect.left || e.clientX>rect.right || e.clientY<rect.top || e.clientY>rect.bottom
}

// Backdrop and Escape use the same cancellation path, including nested confirmations.
export function NoteDialog({dismiss,busy=false,...props}:Props) {
  const pressedOutside=useRef(false)
  return <dialog {...props} closedby={busy?'none':'any'}
    onCancel={e=>{
      if(busy || dismiss)e.preventDefault()
      if(!busy)dismiss?.()
    }}
    onPointerDown={e=>{
      if('closedBy' in HTMLDialogElement.prototype)return
      pressedOutside.current=e.isPrimary && e.button===0 && !busy && outside(e)
    }}
    onPointerCancel={()=>{pressedOutside.current=false}}
    onClick={e=>{
      // Older browsers lack light dismissal. Never close on a selection dragged out of the dialog.
      if('closedBy' in HTMLDialogElement.prototype)return
      const shouldClose=pressedOutside.current && !busy && outside(e)
      pressedOutside.current=false
      if(shouldClose) {
        if(dismiss)dismiss()
        else e.currentTarget.close()
      }
    }}/>
}
