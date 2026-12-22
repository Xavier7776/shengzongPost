import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterAll, beforeAll, expect, it, vi } from 'vitest'
import { WorkspaceDialogs, useDecision } from '@/features/notes/WorkspaceDialogs'

const proto=HTMLDialogElement.prototype
const original=Object.getOwnPropertyDescriptors(proto)
beforeAll(()=>{
  Object.defineProperty(proto,'showModal',{configurable:true,value:function(this:HTMLDialogElement){this.setAttribute('open','')}})
  Object.defineProperty(proto,'close',{configurable:true,value:function(this:HTMLDialogElement){this.removeAttribute('open')}})
})
afterAll(()=>{
  for(const method of ['showModal','close'] as const) {
    if(original[method]) Object.defineProperty(proto,method,original[method])
    else Reflect.deleteProperty(proto,method)
  }
})

function setup() {
  const result=vi.fn()
  function Example() {
    const decide=useDecision()
    return <>
      <button onClick={()=>void decide({title:'新建目录',action:'创建目录',folders:['前端']}).then(result)}>打开</button>
      <button onClick={()=>void decide({title:'创建并移动',action:'移动',folders:['前端'],current:'前端'}).then(result)}>移动笔记</button>
      <button onClick={()=>void decide({title:'删除笔记？',action:'删除',danger:true}).then(result)}>删除笔记</button>
    </>
  }
  render(<WorkspaceDialogs><Example/></WorkspaceDialogs>)
  return result
}
const button=(name:string)=>screen.getByRole('button',{name})
it('focuses the input, rejects blank and duplicate folders, and normalizes names',async()=>{
  const result=setup()
  fireEvent.click(button('打开'))
  const input=screen.getByRole('textbox',{name:'目录名称'})
  expect(input).toHaveFocus()
  expect(button('创建目录')).toBeDisabled()
  fireEvent.change(input,{target:{value:' 前端 '}})
  expect(button('创建目录')).toBeDisabled()
  expect(screen.getByText('这个目录已存在')).toBeVisible()
  fireEvent.change(input,{target:{value:'  新目录  '}})
  fireEvent.click(button('创建目录'))
  await waitFor(()=>expect(result).toHaveBeenCalledWith('新目录'))
  expect(screen.queryByRole('dialog')).toBeNull()
})
it('keeps unclassified distinct from cancellation in the folder picker',async()=>{
  const result=setup()
  fireEvent.click(button('移动笔记'))
  expect(button('前端')).toHaveAttribute('aria-pressed','true')
  fireEvent.click(button('未分类'))
  await waitFor(()=>expect(result).toHaveBeenCalledWith(''))
  fireEvent.click(button('移动笔记'))
  fireEvent.click(button('新建目录'))
  fireEvent.click(button('取消'))
  await waitFor(()=>expect(result).toHaveBeenLastCalledWith(null))
})
it('resolves destructive actions only on explicit confirmation',async()=>{
  const result=setup()
  fireEvent.click(button('删除笔记'))
  fireEvent.click(button('取消'))
  await waitFor(()=>expect(result).toHaveBeenCalledWith(null))
  fireEvent.click(button('删除笔记'))
  fireEvent.click(button('删除'))
  await waitFor(()=>expect(result).toHaveBeenLastCalledWith('ok'))
})
