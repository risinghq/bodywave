import { For } from 'solid-js'
import type { Mechanism, Solution, Station, Tensor } from '../event'
import { compass, mechanism, moment } from '../format'
import { Piece, Plot, signed, ticks } from './frame'
import { SubeventRate } from './moment-rate'

/** Everything a subevent solution shows, in one surface. */
export function SolutionFigures(props: { solution: Solution }) {
  return (
    <div class="surface pieces">
      <SubeventRate solution={props.solution} />
      <div class="pair">
        <Rupture solution={props.solution} />
        <Stations stations={props.solution.stations} />
      </div>
      <Mechanisms solution={props.solution} />
    </div>
  )
}

/** When and where each patch slipped. Distance alone would stack patches that
 * slipped in the same place at different times. */
export function Rupture(props: { solution: Solution }) {
  const H = 280
  const pad = { l: 28, r: 8, t: 12, b: 24 }
  const subs = () => props.solution.subevents
  const distances = () => subs().map((s) => s.distance)
  const lo = () => Math.min(0, ...distances()) - 15
  const hi = () => Math.max(0, ...distances()) + 15
  const late = () => Math.max(...subs().map((s) => s.time)) * 1.15 + 1
  // The hypocentre sits above the axis, clear of the tick labels.
  const y = (t: number) => H - pad.b - 16 - (t / late()) * (H - pad.t - pad.b - 16)
  const top = () => Math.max(...subs().map((s) => s.mechanism.moment))
  const r = (m: number) => 4 + 12 * Math.sqrt(m / top())
  const toward = () => compass(subs()[0]?.azimuth ?? 0)
  return (
    <Piece
      title="Along the fault"
      note={`Each circle is a subevent, sized by its moment. The star is where the rupture started.`}
    >
      <p class="unit">seconds after the origin</p>
      <Plot label="Subevents by distance along the fault and time" height={() => H}>
        {(width) => {
          const x = (d: number) =>
            pad.l + ((d - lo()) / (hi() - lo())) * (width() - pad.l - pad.r)
          return (
            <>
              <For each={ticks(0, late(), 4)}>
                {(t) => (
                  <g>
                    <line class="grid" x1={pad.l} x2={width() - pad.r} y1={y(t)} y2={y(t)} />
                    <text class="tick" x={pad.l - 8} y={y(t)} text-anchor="end" dy="0.32em">
                      {t}
                    </text>
                  </g>
                )}
              </For>
              <For each={ticks(lo(), hi(), 5)}>
                {(d) => (
                  <text class="tick" x={x(d)} y={H - 4} text-anchor="middle">
                    {signed(d)}
                  </text>
                )}
              </For>
              <For each={subs()}>
                {(s) => (
                  <circle class="patch" cx={x(s.distance)} cy={y(s.time)} r={r(s.mechanism.moment)}>
                    <title>{`${s.time.toFixed(1)} s, ${s.distance.toFixed(0)} km, ${moment(s.mechanism)}`}</title>
                  </circle>
                )}
              </For>
              <text class="star" x={x(0)} y={y(0)} text-anchor="middle" dy="0.35em">
                ★
              </text>
            </>
          )
        }}
      </Plot>
      <p class="unit end">km along the fault, {toward()} to the right</p>
    </Piece>
  )
}

/** Stations by distance and direction from the epicentre. */
export function Stations(props: { stations: Station[] }) {
  const R = 130
  const C = 150
  const far = () =>
    Math.max(90, Math.ceil(Math.max(...props.stations.map((s) => s.distance)) / 30) * 30)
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

export function Mechanisms(props: { solution: Solution }) {
  return (
    <Piece
      title="How the fault moved"
      note="Beach balls seen from above. Shaded parts are where the first P wave pushes; white parts are where it pulls. The numbers are strike/dip/rake."
    >
      <div class="balls">
        <BeachBall
          class="all"
          label="All together"
          tensor={props.solution.tensor}
          mechanism={props.solution.mechanism}
        />
        <For each={props.solution.subevents.toSorted((a, b) => a.time - b.time)}>
          {(s) => (
            <BeachBall
              label={`Subevent at ${s.time.toFixed(1)} s`}
              tensor={s.tensor}
              mechanism={s.mechanism}
            />
          )}
        </For>
      </div>
    </Piece>
  )
}

function BeachBall(props: { label: string; tensor: Tensor; mechanism: Mechanism; class?: string }) {
  const R = 44
  return (
    <figure class={`ball ${props.class ?? ''}`}>
      <svg viewBox="-50 -50 100 100" role="img" aria-label={`Beach ball, ${mechanism(props.mechanism)}`}>
        <path class="shade" d={shaded(props.tensor, R)} />
        <circle class="rim" r={R} />
      </svg>
      <figcaption>
        <strong>{props.label}</strong>
        <span>{mechanism(props.mechanism)}</span>
        <span>{moment(props.mechanism)}</span>
      </figcaption>
    </figure>
  )
}

/** The P-wave sign of a moment tensor `t` for a ray leaving downward at
 * takeoff angle `i` from the vertical and azimuth `az`, both in radians.
 * The tensor is in the up, south, east frame. */
function radiation(t: Tensor, i: number, az: number): number {
  const r = -Math.cos(i)
  const s = -Math.sin(i) * Math.cos(az)
  const e = Math.sin(i) * Math.sin(az)
  return (
    t.mrr * r * r + t.mtt * s * s + t.mpp * e * e + 2 * (t.mrt * r * s + t.mrp * r * e + t.mtp * s * e)
  )
}

/** The compressional parts of a beach ball of radius `R`, as one path. */
function shaded(t: Tensor, R: number): string {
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
