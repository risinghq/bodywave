import { createSignal, For, Show } from 'solid-js'
import type { Cell, Slip } from '../event'
import { compass } from '../format'
import { Piece, Plot, signed, ticks } from './frame'

const PAD = { l: 32, r: 8, t: 24, b: 44 }
/** px, so a fault as deep as it is long still fits a screen with its title. */
const TALLEST = 340
/** The share of the largest slip below which a direction is noise. */
const FAINT = 0.1

/** How far each cell of the fault slid, on the plane seen face on: strike runs
 * right and depth runs down. */
export function SlipMap(props: { slip: Slip }) {
  const [pointed, setPointed] = createSignal<Cell>()
  const plane = () => props.slip.plane
  const most = () => props.slip.cells.reduce((a, b) => (b.slip > a.slip ? b : a))
  const describe = (c: Cell) =>
    `${c.slip.toFixed(1)} m, ${where(c, plane().strike)}, ${Math.round(c.depth)} km deep`

  const long = () => plane().along_strike.count * plane().along_strike.spacing
  const deep = () => plane().down_dip.count * plane().down_dip.spacing
  /** px per km, the same both ways. */
  const scale = (width: number) => Math.min((width - PAD.l - PAD.r) / long(), TALLEST / deep())

  return (
    <Piece
      title="Slip on the fault"
      note={`The fault plane seen face on. The star is where the rupture started, and arrows show which way the upper side moved. The plane dips ${Math.round(plane().dip)}° toward the ${compass(plane().strike + 90)}.`}
    >
      <div class="reading">
        <p>
          <Show when={pointed()} fallback={`Most slip: ${describe(most())}`}>
            {(cell) => describe(cell())}
          </Show>
        </p>
        <p class="ramp">
          0<i />
          {most().slip.toFixed(1)} m
        </p>
      </div>
      <Plot
        label={`Slip on the fault plane. Most slip: ${describe(most())}.`}
        height={(width) => deep() * scale(width) + PAD.t + PAD.b}
        // A lifted finger also leaves, and the reading of a tapped cell must stay.
        onPointerLeave={(ev) => ev.pointerType === 'mouse' && setPointed(undefined)}
      >
        {(width) => {
          const k = () => scale(width())
          const left = () => PAD.l + (width() - PAD.l - PAD.r - long() * k()) / 2
          const x = (km: number) => {
            const side = plane().along_strike
            return left() + (km + (side.reference - 0.5) * side.spacing) * k()
          }
          const y = (km: number) => {
            const side = plane().down_dip
            return PAD.t + (km + (side.reference - 0.5) * side.spacing) * k()
          }
          const w = () => plane().along_strike.spacing * k()
          const h = () => plane().down_dip.spacing * k()
          const sine = () => Math.sin((plane().dip * Math.PI) / 180)
          const top = () => -(plane().down_dip.reference - 0.5) * plane().down_dip.spacing
          const start = () => -(plane().along_strike.reference - 0.5) * plane().along_strike.spacing
          const depth = (km: number) => plane().depth + km * sine()
          return (
            <>
              <For each={props.slip.cells}>
                {(c) => {
                  const share = () => c.slip / most().slip
                  return (
                    <g onPointerEnter={() => setPointed(c)}>
                      {/* The gap between cells still belongs to a cell, so the reading does not flicker. */}
                      <rect
                        class="hit"
                        x={x(c.x) - w() / 2}
                        y={y(c.y) - h() / 2}
                        width={w()}
                        height={h()}
                      />
                      <rect
                        class="cell"
                        style={{ '--share': share() }}
                        x={x(c.x) - w() / 2 + 1}
                        y={y(c.y) - h() / 2 + 1}
                        width={w() - 2}
                        height={h() - 2}
                        rx={2}
                      />
                      {/* The star takes the place of an arrow in the cell the rupture started in. */}
                      <Show when={share() > FAINT && (c.x !== 0 || c.y !== 0)}>
                        <path
                          class={share() > 0.5 ? 'arrow light' : 'arrow'}
                          d={arrow(Math.min(w(), h()) * 0.7 * Math.sqrt(share()))}
                          transform={`translate(${x(c.x)} ${y(c.y)}) rotate(${-c.rake})`}
                        />
                      </Show>
                    </g>
                  )
                }}
              </For>
              {/* The grid is often narrower than the column, so its axis names go with it. */}
              <text class="unit" x={left() - PAD.l} y={12}>
                km deep
              </text>
              <text
                class="unit"
                x={left() + long() * k()}
                y={PAD.t + deep() * k() + 38}
                text-anchor="end"
              >
                km along the fault, {compass(plane().strike)} to the right
              </text>
              <text class="star"x={x(0)} y={y(0)} text-anchor="middle" dy="0.35em">
                ★
              </text>
              <For each={ticks(Math.max(0, depth(top())), depth(top() + deep()), 4)}>
                {(d) => (
                  <text
                    class="tick"
                    x={left() - 8}
                    y={y((d - plane().depth) / sine())}
                    text-anchor="end"
                    dy="0.32em"
                  >
                    {d}
                  </text>
                )}
              </For>
              <For each={ticks(start(), start() + long(), 6)}>
                {(d) => (
                  <text
                    class="tick"
                    x={x(d)}
                    y={PAD.t + deep() * k() + 18}
                    text-anchor="middle"
                  >
                    {signed(d)}
                  </text>
                )}
              </For>
            </>
          )
        }}
      </Plot>
    </Piece>
  )
}

/** "20 km northwest of the start", for a cell of a fault with this strike. */
function where(cell: Cell, strike: number): string {
  if (cell.x === 0) return 'level with the start'
  const toward = compass(cell.x > 0 ? strike : strike + 180)
  return `${Math.round(Math.abs(cell.x))} km ${toward} of the start`
}

/** An arrow of this length, centred on 0,0 and pointing right. */
function arrow(length: number): string {
  const tip = length / 2
  const head = Math.min(5, length / 3)
  return `M${-tip} 0H${tip}M${tip - head} ${-head}L${tip} 0L${tip - head} ${head}`
}
