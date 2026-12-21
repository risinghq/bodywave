import { For, Show } from 'solid-js'
import type { Event, Station, Subevent } from './event'

/** The solution drawn from the numbers in solution.json, so each part takes
 * the site's fonts and colours and can be read at any width. */
export function Pieces(props: { event: Event }) {
  return (
    <div class="pieces">
      <MomentRate event={props.event} />
      <div class="pair">
        <Rupture event={props.event} />
        <Stations stations={props.event.stations} />
      </div>
      <Mechanisms event={props.event} />
    </div>
  )
}

function Piece(props: { title: string; note?: string; children: unknown }) {
  return (
    <section class="piece">
      <h3 class="label">{props.title}</h3>
      {props.children as never}
      <Show when={props.note}>
        <p class="note">{props.note}</p>
      </Show>
    </section>
  )
}

/** "9.84 × 10²⁰" without the unit. */
function sci(x: number): string {
  const e = Math.floor(Math.log10(x))
  return `${(x / 10 ** e).toFixed(2)}e${e}`
}

/** The tick spacing, in a 1-2-5 sequence, that gives about `n` ticks over `max`. */
function step(max: number, n: number): number {
  const raw = max / n
  const base = 10 ** Math.floor(Math.log10(raw))
  const f = raw / base
  return (f < 1.5 ? 1 : f < 3.5 ? 2 : f < 7.5 ? 5 : 10) * base
}

/** The moment rate of one subevent at time `t`: a trapezoid that rises over
 * t1, holds until t2, falls over t1 and encloses the subevent's moment. */
function rate(s: Subevent, t1: number, t2: number, t: number): number {
  const x = t - s.time
  const top = s.moment / t2
  if (x <= 0 || x >= t1 + t2) return 0
  if (x < t1) return (top * x) / t1
  if (x <= t2) return top
  return (top * (t1 + t2 - x)) / t1
}

function MomentRate(props: { event: Event }) {
  const W = 640
  const H = 220
  const pad = { l: 44, r: 12, t: 12, b: 28 }
  const { t1, t2 } = props.event.timeFunction
  const end = () => Math.max(...props.event.subevents.map((s) => s.time)) + t1 + t2
  const xmax = () => Math.ceil(end() / 10) * 10
  const series = () => {
    const n = 240
    const times = Array.from({ length: n + 1 }, (_, i) => (i / n) * xmax())
    const each = props.event.subevents.map((s) => times.map((t) => rate(s, t1, t2, t)))
    const total = times.map((_, i) => each.reduce((a, r) => a + r[i], 0))
    return { times, each, total }
  }
  const ymax = () => Math.max(...series().total) * 1.08
  const x = (t: number) => pad.l + (t / xmax()) * (W - pad.l - pad.r)
  const y = (v: number) => H - pad.b - (v / ymax()) * (H - pad.t - pad.b)
  const path = (v: number[]) => v.map((r, i) => `${x(series().times[i]).toFixed(1)},${y(r).toFixed(1)}`)
  const area = (v: number[]) => `${x(0)},${y(0)} ${path(v).join(' ')} ${x(xmax())},${y(0)}`
  const xticks = () =>
    Array.from({ length: Math.floor(xmax() / 20) + 1 }, (_, i) => i * 20)
  const yunit = () => 10 ** Math.floor(Math.log10(ymax()))
  const yticks = () => {
    const s = step(ymax() / yunit(), 3)
    return Array.from({ length: Math.floor(ymax() / yunit() / s) + 1 }, (_, i) => i * s)
  }
  return (
    <Piece
      title="Moment rate"
      note={`How fast the fault released moment. Each shaded shape is one subevent; the line is their sum. Total ${sci(props.event.moment)} N m.`}
    >
      <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-label="Moment rate against time">
        <For each={yticks()}>
          {(v) => (
            <g>
              <line class="grid" x1={pad.l} x2={W - pad.r} y1={y(v * yunit())} y2={y(v * yunit())} />
              <text class="tick" x={pad.l - 6} y={y(v * yunit())} text-anchor="end" dy="0.32em">
                {v}
              </text>
            </g>
          )}
        </For>
        <For each={series().each}>
          {(v) => <polygon class="part" points={area(v)} />}
        </For>
        <polyline class="total" points={path(series().total).join(' ')} />
        <For each={xticks()}>
          {(t) => (
            <text class="tick" x={x(t)} y={H - pad.b + 16} text-anchor="middle">
              {t}
            </text>
          )}
        </For>
        <text class="axis" x={W - pad.r} y={H - 2} text-anchor="end">
          seconds after the origin
        </text>
        <text class="axis" x={0} y={pad.t - 2}>
          ×10{Math.round(Math.log10(yunit()))} N m/s
        </text>
      </svg>
    </Piece>
  )
}

/** The patches along the fault, sized by their moment. */
function Rupture(props: { event: Event }) {
  const W = 320
  const H = 150
  const pad = 28
  const subs = () => props.event.subevents
  const lo = () => Math.min(0, ...subs().map((s) => s.distance)) - 10
  const hi = () => Math.max(0, ...subs().map((s) => s.distance)) + 10
  const x = (d: number) => pad + ((d - lo()) / (hi() - lo())) * (W - 2 * pad)
  const top = () => Math.max(...subs().map((s) => s.moment))
  const r = (m: number) => 5 + 13 * Math.sqrt(m / top())
  const azimuth = () => Math.round(subs()[0]?.azimuth ?? 0)
  const ticks = () => {
    const s = step(hi() - lo(), 5)
    const first = Math.ceil(lo() / s) * s
    return Array.from({ length: Math.floor((hi() - first) / s) + 1 }, (_, i) => first + i * s)
  }
  return (
    <Piece
      title="Along the fault"
      note={`Each circle is a subevent, sized by its moment, labelled with the second it began. The fault grid runs toward ${azimuth()}° from north; the star is the hypocentre.`}
    >
      <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-label="Subevents along the fault grid">
        <line class="grid" x1={pad} x2={W - pad} y1={70} y2={70} />
        <For each={ticks()}>
          {(d) => (
            <text class="tick" x={x(d)} y={H - 22} text-anchor="middle">
              {d}
            </text>
          )}
        </For>
        <text class="axis" x={W - pad} y={H - 4} text-anchor="end">
          km from the hypocentre
        </text>
        <For each={subs()}>
          {(s, i) => (
            <g>
              <circle class="patch" cx={x(s.distance)} cy={70} r={r(s.moment)} />
              <text
                class="tick"
                x={x(s.distance)}
                y={i() % 2 ? 70 + r(s.moment) + 12 : 70 - r(s.moment) - 6}
                text-anchor="middle"
              >
                {s.time.toFixed(1)} s
              </text>
            </g>
          )}
        </For>
        <text class="star" x={x(0)} y={70} text-anchor="middle" dy="0.35em">
          ★
        </text>
      </svg>
    </Piece>
  )
}

/** Stations by distance and direction from the epicentre. */
function Stations(props: { stations: Station[] }) {
  const R = 120
  const C = 130
  const far = () => Math.max(90, Math.ceil(Math.max(...props.stations.map((s) => s.distance)) / 30) * 30)
  const at = (s: Station) => {
    const rho = (s.distance / far()) * R
    const a = (s.azimuth * Math.PI) / 180
    return { x: C + rho * Math.sin(a), y: C - rho * Math.cos(a) }
  }
  const rings = () => Array.from({ length: far() / 30 }, (_, i) => (i + 1) * 30)
  return (
    <Piece
      title="Stations"
      note={`${props.stations.length} stations, placed by their distance and direction from the epicentre in the middle. Rings are every 30° of arc.`}
    >
      <svg viewBox={`0 0 ${2 * C} ${2 * C}`} role="img" aria-label="Station map">
        <For each={rings()}>
          {(d) => (
            <g>
              <circle class="ring" cx={C} cy={C} r={(d / far()) * R} />
              <text class="tick" x={C + 3} y={C - (d / far()) * R - 3}>
                {d}°
              </text>
            </g>
          )}
        </For>
        <line class="grid" x1={C} x2={C} y1={C - R} y2={C + R} />
        <line class="grid" x1={C - R} x2={C + R} y1={C} y2={C} />
        <text class="axis" x={C} y={8} text-anchor="middle">
          N
        </text>
        <For each={props.stations}>
          {(s) => (
            <circle class="station" cx={at(s).x} cy={at(s).y} r={3.5}>
              <title>{`${s.name}, ${s.distance.toFixed(0)}°`}</title>
            </circle>
          )}
        </For>
        <circle class="source" cx={C} cy={C} r={4} />
      </svg>
    </Piece>
  )
}

/** The P-wave sign of a moment tensor `t` for a ray leaving downward at
 * takeoff angle `i` from the vertical and azimuth `az`, both in radians.
 * The tensor is in the up, south, east frame. */
function radiation(t: Subevent['tensor'], i: number, az: number): number {
  const r = -Math.cos(i)
  const s = -Math.sin(i) * Math.cos(az)
  const e = Math.sin(i) * Math.sin(az)
  return (
    t.mrr * r * r + t.mtt * s * s + t.mpp * e * e + 2 * (t.mrt * r * s + t.mrp * r * e + t.mtp * s * e)
  )
}

/** The compressional parts of a beach ball of radius `R`, as one path. */
function shaded(t: Subevent['tensor'], R: number): string {
  const sectors = 360
  const rings = 48
  const out: string[] = []
  const point = (rho: number, a: number) =>
    `${(R * rho * Math.sin(a)).toFixed(2)} ${(-R * rho * Math.cos(a)).toFixed(2)}`
  for (let k = 0; k < sectors; k++) {
    const a0 = (k / sectors) * 2 * Math.PI
    const a1 = ((k + 1) / sectors) * 2 * Math.PI
    const mid = (a0 + a1) / 2
    // Ring edges are equally spaced in radius; the angle is recovered from it.
    const sign = (rho: number) => radiation(t, 2 * Math.asin(Math.min(1, rho / Math.SQRT2)), mid)
    let from: number | undefined
    let prev = sign(0)
    if (prev > 0) from = 0
    for (let j = 1; j <= rings; j++) {
      const rho = j / rings
      const v = sign(rho)
      if (v > 0 !== prev > 0) {
        const cross = (j - 1) / rings + (prev / (prev - v)) / rings
        if (v > 0) from = cross
        else if (from !== undefined) {
          out.push(wedge(from, cross))
          from = undefined
        }
      }
      prev = v
    }
    if (from !== undefined) out.push(wedge(from, 1))

    function wedge(a: number, b: number): string {
      return `M${point(a, a0)}L${point(b, a0)}L${point(b, a1)}L${point(a, a1)}Z`
    }
  }
  return out.join('')
}

function BeachBall(props: { sub: Subevent; label: string; detail: string }) {
  const R = 44
  return (
    <figure class="ball">
      <svg viewBox="-50 -50 100 100" role="img" aria-label={`Beach ball, ${props.detail}`}>
        <path class="shade" d={shaded(props.sub.tensor, R)} />
        <circle class="rim" r={R} />
      </svg>
      <figcaption>
        <strong>{props.label}</strong>
        <For each={props.detail.split(' · ')}>{(line) => <span>{line}</span>}</For>
      </figcaption>
    </figure>
  )
}

function Mechanisms(props: { event: Event }) {
  const e = () => props.event
  const sum = () => {
    const keys = ['mrr', 'mtt', 'mpp', 'mrt', 'mrp', 'mtp'] as const
    return Object.fromEntries(
      keys.map((k) => [k, e().subevents.reduce((a, s) => a + s.tensor[k], 0)]),
    ) as Subevent['tensor']
  }
  const total = (): Subevent => ({
    time: 0,
    distance: 0,
    azimuth: 0,
    depth: e().depth,
    moment: e().moment,
    strike: e().strike,
    dip: e().dip,
    rake: e().rake,
    tensor: sum(),
  })
  const angles = (s: Subevent) =>
    `${Math.round(s.strike)}/${Math.round(s.dip)}/${Math.round(s.rake)} · ${sci(s.moment)} N m`
  return (
    <Piece
      title="How the fault moved"
      note="Beach balls seen from above. Shaded parts are where the first P wave pushes; white parts are where it pulls. The numbers are strike/dip/rake."
    >
      <div class="balls">
        <For each={e().subevents}>
          {(s, i) => (
            <BeachBall sub={s} label={`Subevent ${i() + 1} at ${s.time.toFixed(1)} s`} detail={angles(s)} />
          )}
        </For>
        <BeachBall
          sub={total()}
          label="All together"
          detail={`${mechanismOf(e())} · ${sci(e().moment)} N m`}
        />
      </div>
    </Piece>
  )
}

function mechanismOf(e: Event): string {
  return [e.strike, e.dip, e.rake].map((x) => Math.round(x)).join('/')
}
