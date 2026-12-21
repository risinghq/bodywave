import { For } from 'solid-js'
import type { Slip, Solution, Subevent } from '../event'
import { moment, power } from '../format'
import { Piece, Plot, ticks } from './frame'

const HEIGHT = 220
const PAD = { l: 32, r: 8, t: 8, b: 24 }

/** A moment rate in N m/s, sampled every `interval` seconds from the origin. */
interface Rate {
  interval: number
  total: number[]
  /** The curves that add up to the total. */
  parts: number[][]
}

/** The moment rate of the subevents, each a shape under the line of their sum. */
export function SubeventRate(props: { solution: Solution }) {
  return (
    <MomentRate
      rate={ofSubevents(props.solution)}
      note={`How fast the fault released moment. Each shaded shape is one subevent and the line is their sum. Total ${moment(props.solution.mechanism)}.`}
    />
  )
}

/** The moment rate of the whole fault plane in the slip model. */
export function SlipRate(props: { slip: Slip }) {
  return (
    <MomentRate
      rate={ofSlip(props.slip)}
      note={`How fast the fault released moment, summed over the plane. Total ${moment(props.slip)}.`}
    />
  )
}

function ofSubevents(s: Solution): Rate {
  const { t1, t2 } = s.time_function
  const end = Math.max(...s.subevents.map((x) => x.time)) + t1 + t2
  const samples = 240
  const interval = (Math.ceil(end / 10) * 10) / samples
  const parts = s.subevents.map((x) =>
    Array.from({ length: samples + 1 }, (_, i) => trapezoid(x, t1, t2, i * interval)),
  )
  const total = parts[0].map((_, i) => parts.reduce((sum, p) => sum + p[i], 0))
  return { interval, total, parts }
}

/** The moment rate of one subevent at time `t`: a trapezoid that rises over
 * t1, holds until t2, falls over t1 and encloses the subevent's moment. */
function trapezoid(s: Subevent, t1: number, t2: number, t: number): number {
  const x = t - s.time
  const top = s.mechanism.moment / t2
  if (x <= 0 || x >= t1 + t2) return 0
  if (x < t1) return (top * x) / t1
  if (x <= t2) return top
  return (top * (t1 + t2 - x)) / t1
}

/** The curve up to the next ten seconds after the fault stops. */
function ofSlip(s: Slip): Rate {
  const { interval, values } = s.moment_rate
  const last = values.findLastIndex((v) => v > 0)
  const length = Math.round((Math.ceil((last * interval) / 10) * 10) / interval) + 1
  return { interval, total: Array.from({ length }, (_, i) => values[i] ?? 0), parts: [] }
}

function MomentRate(props: { rate: Rate; note: string }) {
  const end = () => (props.rate.total.length - 1) * props.rate.interval
  const peak = () => Math.max(...props.rate.total)
  const unit = () => 10 ** Math.floor(Math.log10(peak()))
  const fastest = () => Math.round(props.rate.total.indexOf(peak()) * props.rate.interval)
  return (
    <Piece title="Moment rate" note={props.note}>
      <p class="unit">{power(Math.round(Math.log10(unit())))} N m/s</p>
      <Plot
        label={`Moment rate against time. It peaks about ${fastest()} seconds after the origin.`}
        height={() => HEIGHT}
      >
        {(width) => {
          const x = (t: number) => PAD.l + (t / end()) * (width() - PAD.l - PAD.r)
          const y = (v: number) =>
            HEIGHT - PAD.b - (v / (peak() * 1.08)) * (HEIGHT - PAD.t - PAD.b)
          const line = (values: number[]) =>
            values
              .map((v, i) => `${x(i * props.rate.interval).toFixed(1)},${y(v).toFixed(1)}`)
              .join(' ')
          const area = (values: number[]) => `${x(0)},${y(0)} ${line(values)} ${x(end())},${y(0)}`
          return (
            <>
              <For each={ticks(0, (peak() * 1.08) / unit(), 3)}>
                {(v) => (
                  <g>
                    <line
                      class="grid"
                      x1={PAD.l}
                      x2={width() - PAD.r}
                      y1={y(v * unit())}
                      y2={y(v * unit())}
                    />
                    <text class="tick" x={PAD.l - 8} y={y(v * unit())} text-anchor="end" dy="0.32em">
                      {v}
                    </text>
                  </g>
                )}
              </For>
              <For each={props.rate.parts.length ? props.rate.parts : [props.rate.total]}>
                {(part) => <polygon class="part" points={area(part)} />}
              </For>
              <polyline class="total" points={line(props.rate.total)} />
              <For each={ticks(0, end(), 5)}>
                {(t) => (
                  <text class="tick" x={x(t)} y={HEIGHT - 4} text-anchor="middle">
                    {t}
                  </text>
                )}
              </For>
            </>
          )
        }}
      </Plot>
      <p class="unit end">seconds after the origin</p>
    </Piece>
  )
}
