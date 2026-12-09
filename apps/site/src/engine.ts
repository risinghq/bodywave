import type { Answer, Calls, Request } from './worker'

export type { Device, Inverted, Listed, NewEvent } from './worker'

const worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' })
const waiting = new Map<number, { resolve: (v: never) => void; reject: (e: Error) => void }>()
let next = 0

worker.onmessage = ({ data }: MessageEvent<Answer>) => {
  const call = waiting.get(data.id)
  waiting.delete(data.id)
  if ('error' in data) call?.reject(new Error(data.error))
  else call?.resolve(data.result as never)
}

/** Calls `name` in the worker; the worker runs one call at a time. */
export function call<K extends keyof Calls>(
  name: K,
  ...args: Parameters<Calls[K]>
): Promise<ReturnType<Calls[K]>> {
  const id = next++
  return new Promise((resolve, reject) => {
    waiting.set(id, { resolve, reject })
    worker.postMessage({ id, call: name, args } satisfies Request)
  })
}
