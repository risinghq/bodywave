/** Runs the inversion off the page's thread. Its requests are synchronous
 * XMLHttpRequests, which only a dedicated worker may send. */
import init, { invert, Login, new_event, search } from './wasm/bodywave_wasm'
import wasmUrl from './wasm/bodywave_wasm_bg.wasm?url'

export interface Listed {
  id: string
  when: string
  latitude: number
  longitude: number
  depth: number
  magnitude: number
  kind: string
  place: string
}

export interface NewEvent {
  event: string
  structure: string
  title: string
  magnitude: number
}

export interface Inverted {
  summary: string
  solution: string
  fits: string
  json: string
  quakeml: string
}

export interface Device {
  address: string
  code: string
  interval: number
  expires_in: number
}

let login: Login | undefined

/** Every call the page can make, by name. */
const calls = {
  search: (from: string, min: number, limit: number): Listed[] =>
    JSON.parse(search(from, undefined, min, limit)),
  newEvent: (id: string): NewEvent => JSON.parse(new_event(id)),
  invert: (event: string, structure: string, token: string | undefined): Inverted =>
    JSON.parse(invert(event, structure, token)),
  loginStart: (): Device => {
    login = Login.start()
    return {
      address: login.address,
      code: login.code,
      interval: login.interval,
      expires_in: login.expires_in,
    }
  },
  /** "pending", "slow_down", or the access token once the person confirmed. */
  loginPoll: (): { state: 'pending' | 'slow_down' } | { token: string } => {
    if (!login) throw new Error('no login was started')
    const state = login.poll()
    return state === 'done' ? { token: login.token! } : { state: state as 'pending' | 'slow_down' }
  },
}

export type Calls = typeof calls
export type Request = { id: number; call: keyof Calls; args: unknown[] }
export type Answer = { id: number; result: unknown } | { id: number; error: string }

const ready = init({ module_or_path: wasmUrl })
const scope = self as unknown as {
  onmessage: (e: MessageEvent<Request>) => void
  postMessage: (answer: Answer) => void
}

scope.onmessage = async ({ data: { id, call, args } }) => {
  try {
    await ready
    const result = (calls[call] as (...a: unknown[]) => unknown)(...args)
    scope.postMessage({ id, result })
  } catch (e) {
    scope.postMessage({ id, error: e instanceof Error ? e.message : String(e) })
  }
}
