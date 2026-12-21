import { For, Show } from 'solid-js'
import type { Event, Station, Subevent } from './event'
import { mechanism, moment, power } from './format'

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
      <h3>{props.title}</h3>
      {props.children as never}
      <Show when={props.note}>
        <p class="note">{props.note}</p>
      </Show>
    </section>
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
function ticks(lo: number, hi: number, n: number): number[] {
  const s = step(hi - lo, n)
  const first = Math.ceil(lo / s)
  // Rounded, since a step below one multiplies to values like 0.6000000000000001.
  return Array.from({ length: Math.floor(hi / s) - first + 1 }, (_, i) => Number(((first + i) * s).toPrecision(6)))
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
  const pad = { l: 44, r: 12, t: 12, b: 32 }
  const shape = () => props.event.timeFunction
  const end = () => Math.max(...props.event.subevents.map((s) => s.time)) + shape().t1 + shape().t2
  const xmax = () => Math.ceil(end() / 10) * 10
  const series = () => {
    const n = 240
    const { t1, t2 } = shape()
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
  const yunit = () => 10 ** Math.floor(Math.log10(ymax()))
  return (
    <Piece
      title="Moment rate"
      note={`How fast the fault released moment. Each shaded shape is one subevent; the line is their sum. Total ${moment(props.event)}.`}
    >
      <p class="unit">{power(Math.round(Math.log10(yunit())))} N m/s</p>
      <svg class="wide" viewBox={`0 0 ${W} ${H}`} role="img" aria-label="Moment rate against time">
        <For each={ticks(0, ymax() / yunit(), 3)}>
          {(v) => (
            <g>
              <line class="grid" x1={pad.l} x2={W - pad.r} y1={y(v * yunit())} y2={y(v * yunit())} />
              <text class="tick" x={pad.l - 8} y={y(v * yunit())} text-anchor="end" dy="0.32em">
                {v}
              </text>
            </g>
          )}
        </For>
        <For each={series().each}>{(v) => <polygon class="part" points={area(v)} />}</For>
        <polyline class="total" points={path(series().total).join(' ')} />
        <For each={ticks(0, xmax(), 5)}>
          {(t) => (
            <text class="tick" x={x(t)} y={H - 6} text-anchor="middle">
              {t}
            </text>
          )}
        </For>
      </svg>
      <p class="unit end">seconds after the origin</p>
    </Piece>
  )
}

/** When and where each patch slipped. Distance alone would stack patches that
 * slipped in the same place at different times. */
function Rupture(props: { event: Event }) {
  const W = 320
  const H = 280
  const pad = { l: 32, r: 12, t: 12, b: 24 }
  const subs = () => props.event.subevents
  const distances = () => subs().map((s) => s.distance)
  const lo = () => Math.min(0, ...distances()) - 15
  const hi = () => Math.max(0, ...distances()) + 15
  const late = () => Math.max(...subs().map((s) => s.time)) * 1.15 + 1
  const x = (d: number) => pad.l + ((d - lo()) / (hi() - lo())) * (W - pad.l - pad.r)
  // The hypocentre sits above the axis, clear of the tick labels.
  const y = (t: number) => H - pad.b - 16 - (t / late()) * (H - pad.t - pad.b - 16)
  const top = () => Math.max(...subs().map((s) => s.moment))
  const r = (m: number) => 4 + 12 * Math.sqrt(m / top())
  const azimuth = () => Math.round(subs()[0]?.azimuth ?? 0)
  return (
    <Piece
      title="Along the fault"
      note={`Each circle is a subevent, sized by its moment. Distance is measured from the hypocentre, the star, toward ${azimuth()}° from north.`}
    >
      <p class="unit">seconds after the origin</p>
      <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-label="Subevents by distance along the fault and time">
        <For each={ticks(0, late(), 4)}>
          {(t) => (
            <g>
              <line class="grid" x1={pad.l} x2={W - pad.r} y1={y(t)} y2={y(t)} />
              <text class="tick" x={pad.l - 8} y={y(t)} text-anchor="end" dy="0.32em">
                {t}
              </text>
            </g>
          )}
        </For>
        <For each={ticks(lo(), hi(), 5)}>
          {(d) => (
            <text class="tick" x={x(d)} y={H - 4} text-anchor="middle">
              {String(d).replace('-', '−')}
            </text>
          )}
        </For>
        <For each={subs()}>
          {(s) => (
            <circle class="patch" cx={x(s.distance)} cy={y(s.time)} r={r(s.moment)}>
              <title>{`${s.time.toFixed(1)} s, ${s.distance.toFixed(0)} km, ${moment(s)}`}</title>
            </circle>
          )}
        </For>
        <text class="star" x={x(0)} y={y(0)} text-anchor="middle" dy="0.35em">
          ★
        </text>
      </svg>
      <p class="unit end">km along the fault</p>
    </Piece>
  )
}

/** Stations by distance and direction from the epicentre. */
function Stations(props: { stations: Station[] }) {
  const R = 130
  const C = 150
  const far = () => Math.max(90, Math.ceil(Math.max(...props.stations.map((s) => s.distance)) / 30) * 30)
  const at = (s: Pick<Station, 'distance' | 'azimuth'>) => {
    const rho = (s.distance / far()) * R
    const a = (s.azimuth * Math.PI) / 180
    return { x: C + rho * Math.sin(a), y: C - rho * Math.cos(a) }
  }
  const rings = () => Array.from({ length: far() / 30 }, (_, i) => (i + 1) * 30)
  /** The direction whose ring labels keep farthest from any station. */
  const clear = () => {
    const room = (azimuth: number) =>
      Math.min(
        ...rings().flatMap((distance) => {
          const label = at({ distance, azimuth })
          return props.stations.map((s) => Math.hypot(at(s).x - label.x, at(s).y - label.y))
        }),
      )
    const directions = Array.from({ length: 24 }, (_, i) => i * 15).filter((a) => a % 90 !== 0)
    return directions.reduce((best, a) => (room(a) > room(best) ? a : best))
  }
  return (
    <Piece
      title="Stations"
      note={`${props.stations.length} stations, placed by their distance and direction from the epicentre in the middle. Rings are every 30° of arc.`}
    >
      <svg viewBox={`0 0 ${2 * C} ${2 * C}`} role="img" aria-label="Station map">
        <line class="grid" x1={C} x2={C} y1={C - R} y2={C + R} />
        <line class="grid" x1={C - R} x2={C + R} y1={C} y2={C} />
        <For each={rings()}>{(d) => <circle class="ring" cx={C} cy={C} r={(d / far()) * R} />}</For>
        <For each={rings()}>
          {(d) => {
            const label = () => at({ distance: d, azimuth: clear() })
            return (
              <text class="tick over" x={label().x} y={label().y} text-anchor="middle" dy="0.35em">
                {`${d}°`}
              </text>
            )
          }}
        </For>
        <text class="tick" x={C} y={C - R - 7} text-anchor="middle">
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

function BeachBall(props: { sub: Subevent; label: string; detail: string; total?: boolean }) {
  const R = 44
  return (
    <figure class={props.total ? 'ball all' : 'ball'}>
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
  const angles = (s: Subevent) => `${mechanism(s)} · ${moment(s)}`
  return (
    <Piece
      title="How the fault moved"
      note="Beach balls seen from above. Shaded parts are where the first P wave pushes; white parts are where it pulls. The numbers are strike/dip/rake."
    >
      <div class="balls">
        <BeachBall sub={total()} label="All together" detail={angles(total())} total />
        <For each={e().subevents}>
          {(s, i) => (
            <BeachBall sub={s} label={`Subevent ${i() + 1} at ${s.time.toFixed(1)} s`} detail={angles(s)} />
          )}
        </For>
      </div>
    </Piece>
  )
}
