import type { Answer, Calls, Inverted, Request } from './worker'

export type { Inverted, NewEvent } from './worker'

const waiting = new Map<
  number,
  {
    resolve: (v: never) => void
    reject: (e: Error) => void
    onStage?: (stage: string) => void
  }
>()
let next = 0

/** The worker loads the inversion, so it starts with the first call. */
let worker: Worker | undefined

function start(): Worker {
  const started = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' })
  started.onmessage = ({ data }: MessageEvent<Answer>) => {
    const call = waiting.get(data.id)
    if ('stage' in data) return call?.onStage?.(data.stage)
    waiting.delete(data.id)
    if ('error' in data) call?.reject(new Error(data.error))
    else call?.resolve(data.result as never)
  }
  return started
}

/** The worker runs one call at a time, so a second call waits for the first. */
export function call<K extends keyof Calls>(
  name: K,
  ...args: Parameters<Calls[K]>
): Promise<ReturnType<Calls[K]>> {
  return send(name, args)
}

/** `onStage` hears each stage's name as it starts. */
export function invert(
  event: string,
  structure: string,
  token: string | undefined,
  onStage: (stage: string) => void,
): Promise<Inverted> {
  return send('invert', [event, structure, token], onStage)
}

function send<K extends keyof Calls>(
  name: K,
  args: Parameters<Calls[K]>,
  onStage?: (stage: string) => void,
): Promise<ReturnType<Calls[K]>> {
  const id = next++
  return new Promise((resolve, reject) => {
    waiting.set(id, { resolve, reject, onStage })
    worker ??= start()
    worker.postMessage({ id, call: name, args } satisfies Request)
  })
}
