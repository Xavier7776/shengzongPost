import { randomUUID } from 'node:crypto'

export async function noteCompletion(key: string, signal: AbortSignal, instruction: string, content: unknown) {
  return fetch('https://opencode.ai/inference/go/openai/v1/chat/completions', {
    method:'POST', redirect:'error', signal:AbortSignal.any([signal, AbortSignal.timeout(50000)]),
    headers:{ 'Content-Type':'application/json', Authorization:'Bearer ' + key,
      'User-Agent':'MindStack-Study/1.0', 'x-opencode-session':randomUUID() },
    body:JSON.stringify({
      model:'deepseek-v4.1-flash', stream:false, max_tokens:6000, temperature:0.15,
      messages:[{ role:'system',content:instruction },{ role:'user',content }],
    }),
  })
}
