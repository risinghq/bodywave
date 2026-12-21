/** Runs the inversion off the page's thread. Its requests are synchronous
 * XMLHttpRequests, which only a dedicated worker may send. */
import init, { invert, new_event, search } from './wasm/bodywave_wasm'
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
  /** solution.json. */
  json: string
  /** waveforms.json. */
  waveforms: string
  quakeml: string
}

/** The id of the call being served. The worker serves one call at a time and
 * each call is synchronous, so a stage report belongs to this call. */
let serving = 0

/** Every call the page can make, by name. */
const calls = {
  search: (from: string, min: number, limit: number): Listed[] =>
    JSON.parse(search(from, undefined, min, limit)),
  newEvent: (id: string): NewEvent => JSON.parse(new_event(id)),
  invert: (event: string, structure: string): Inverted =>
    JSON.parse(
      invert(event, structure, (stage: string) => scope.postMessage({ id: serving, stage })),
    ),
}

export type Calls = typeof calls
export type Request = { id: number; call: keyof Calls; args: unknown[] }
export type Answer =
  | { id: number; result: unknown }
  | { id: number; error: string }
  | { id: number; stage: string }

const ready = init({ module_or_path: wasmUrl })
const scope = self as unknown as {
  onmessage: (e: MessageEvent<Request>) => void
  postMessage: (answer: Answer) => void
}

scope.onmessage = async ({ data: { id, call, args } }) => {
  try {
    await ready
    serving = id
    const result = (calls[call] as (...a: unknown[]) => unknown)(...args)
    scope.postMessage({ id, result })
  } catch (e) {
    scope.postMessage({ id, error: e instanceof Error ? e.message : String(e) })
  }
}
