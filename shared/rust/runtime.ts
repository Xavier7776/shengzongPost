function decodeBase64(binary: string) {
  const text = atob(binary)
  const bytes = new Uint8Array(text.length)
  for (let i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i)
  return bytes
}

type Kernel = WebAssembly.Exports & {
  memory: WebAssembly.Memory
  input: (length: number) => number
  run: () => bigint
}

// The module has no imports and cannot access the DOM, files, cookies or network.
// Keep the whole transaction synchronous. WebAssembly memory can grow at either
// boundary, so never retain a typed array across an exported function call.
export function createRuntime(binary: string) {
  let kernel: Kernel | undefined
  const encode = new TextEncoder()
  const decode = new TextDecoder('utf-8', { fatal: true })
  return function invoke<T>(command: string, value: unknown): T {
    if (!kernel) {
      // Decode in native code where supported. Avoid Array.from's temporary
      // array and per-byte callback on the first click into a lazy route.
      const codec = Uint8Array as typeof Uint8Array & {
        fromBase64?: (text: string) => Uint8Array<ArrayBuffer>
      }
      const bytes = codec.fromBase64?.(binary) ?? decodeBase64(binary)
      const compiled = new WebAssembly.Module(bytes)
      kernel = new WebAssembly.Instance(compiled).exports as Kernel
    }
    const input = encode.encode(JSON.stringify([command, value]))
    let response: [string | null, T]
    try {
      const start = kernel.input(input.length)
      new Uint8Array(kernel.memory.buffer, start, input.length).set(input)
      const packed = kernel.run()
      const offset = Number(packed >> BigInt(32))
      const length = Number(BigInt.asUintN(32, packed))
      response = JSON.parse(decode.decode(new Uint8Array(kernel.memory.buffer, offset, length)))
    } catch (error) {
      // A panic traps the instance. A subsequent request starts with clean state.
      kernel = undefined
      throw error
    }
    if (response[0]) throw Error(response[0])
    return response[1]
  }
}
