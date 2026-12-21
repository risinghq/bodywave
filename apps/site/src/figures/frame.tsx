import type { JSX } from '@solidjs/web'
import { createSignal, onSettled, Show } from 'solid-js'

/** One figure: its title, the drawing, and a note on how to read it. */
export function Piece(props: { title: string; note?: string; children: JSX.Element }) {
  return (
    <section class="piece">
      <h3>{props.title}</h3>
      {props.children}
      <Show when={props.note}>
        <p class="note">{props.note}</p>
      </Show>
    </section>
  )
}

/** An SVG drawn at the width of its container, one unit to a pixel, so its text
 * keeps the page's sizes on a phone. It draws nothing while it has no width,
 * as inside a closed details. */
export function Plot(props: {
  label: string
  height: (width: number) => number
  onPointerLeave?: (ev: PointerEvent) => void
  children: (width: () => number) => JSX.Element
}) {
  let box!: HTMLDivElement
  const [width, setWidth] = createSignal(0)
  onSettled(() => {
    const observer = new ResizeObserver(([entry]) => setWidth(Math.floor(entry.contentRect.width)))
    observer.observe(box)
    return () => observer.disconnect()
  })
  return (
    <div class="plot" ref={box}>
      <Show when={width() > 0}>
        <svg
          width={width()}
          height={props.height(width())}
          role="img"
          aria-label={props.label}
          onPointerLeave={(ev) => props.onPointerLeave?.(ev)}
        >
          {props.children(width)}
        </svg>
      </Show>
    </div>
  )
}

/** The tick spacing, in a 1-2-5 sequence, that gives about `n` ticks over `max`. */
function step(max: number, n: number): number {
  const raw = max / n
  const base = 10 ** Math.floor(Math.log10(raw))
  const f = raw / base
  return (f < 1.5 ? 1 : f < 3.5 ? 2 : f < 7.5 ? 5 : 10) * base
}

/** About `n` round ticks from `lo` to `hi`. */
export function ticks(lo: number, hi: number, n: number): number[] {
  const s = step(hi - lo, n)
  const first = Math.ceil(lo / s)
  // Rounded, since a step below one multiplies to values like 0.6000000000000001.
  return Array.from({ length: Math.floor(hi / s) - first + 1 }, (_, i) =>
    Number(((first + i) * s).toPrecision(6)),
  )
}

/** A tick's text, with a minus sign in place of the hyphen. */
export function signed(x: number): string {
  return String(x).replace('-', '−')
}
