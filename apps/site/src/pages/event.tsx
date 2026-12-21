import { useLocation } from '@solidjs/router'
import { createEffect, For, Show } from 'solid-js'
import type { Event, Figure } from '../event'
import { mechanism, minWidth, moment, origin, place, size } from '../format'
import { selected } from '../selected'
import { Missing } from './missing'
import { CopyCommand } from './run'

const CAPTIONS: Record<string, string> = {
  'slip.svg': 'Slip on the fault plane',
  'solution.svg': 'Moment tensor solution and station map',
  'waveforms.svg': 'Observed and synthetic waveforms',
  'slip-waveforms.svg': 'Waveforms of the slip model',
}

/** What to look at in each figure. */
const HINTS: Record<string, string> = {
  'slip.svg':
    'Colour is how far the fault slid, in metres. The star is where the rupture began. The curve above is the moment released over time.',
  'solution.svg':
    'Top: the moment released over time, and the fault grid. Below: how the fault moved in each part of the rupture, and in total.',
  'waveforms.svg': 'Black is what each station recorded. Red is what the solution predicts.',
  'slip-waveforms.svg': 'The same comparison for the slip model.',
}

/** The page opens on the slip when the event has it, else the solution. */
const LEAD = ['slip.svg', 'solution.svg']

function find(e: Event, name: string): Figure | undefined {
  return e.figures.find((f) => f.name === name)
}

function Drawing(props: { event: Event; figure: Figure }) {
  return (
    <figure style={{ 'max-width': `${props.figure.width}px` }}>
      <div class="scroll" tabindex="0" role="group" aria-label={CAPTIONS[props.figure.name]}>
        <img
          src={`/events/${props.event.name}/${props.figure.name}`}
          width={props.figure.width}
          height={props.figure.height}
          style={{ 'min-width': minWidth(props.figure.width) }}
          alt={CAPTIONS[props.figure.name]}
        />
      </div>
      <figcaption>{HINTS[props.figure.name]}</figcaption>
    </figure>
  )
}

/** Figures the reader opens on demand. */
function More(props: { event: Event; title: string; names: string[] }) {
  const figures = () => props.names.flatMap((n) => find(props.event, n) ?? [])
  return (
    <Show when={figures().length > 0}>
      <details class="more">
        <summary>{props.title}</summary>
        <For each={figures()}>{(f) => <Drawing event={props.event} figure={f} />}</For>
      </details>
    </Show>
  )
}

export function EventPage() {
  const location = useLocation()
  const event = () => selected(location.pathname)
  createEffect(
    () => event()?.title,
    (title) => {
      document.title = title ? `${title} · bodywave` : 'Not found · bodywave'
    },
  )
  return (
    <Show when={event()} fallback={<Missing />}>
      {(e) => {
        const leadName = () => LEAD.find((n) => find(e(), n))
        const lead = () => {
          const name = leadName()
          return name ? find(e(), name) : undefined
        }
        return (
          <article>
            <h1>{e().title}</h1>
            <p class="facts">
              Mw {e().magnitude.toFixed(1)} · {origin(e())} · {e().depth} km deep · {place(e())}
            </p>
            <Show when={lead()}>{(f) => <Drawing event={e()} figure={f()} />}</Show>
            <Show when={leadName() === 'slip.svg'}>
              <More event={e()} title="Moment tensor and stations" names={['solution.svg']} />
            </Show>
            <More
              event={e()}
              title="How well the waves fit"
              names={['waveforms.svg', 'slip-waveforms.svg']}
            />
            <details class="more">
              <summary>Numbers</summary>
              <dl class="summary">
                <div>
                  <dt>Moment</dt>
                  <dd>{moment(e())}</dd>
                </div>
                <div>
                  <dt>Strike/dip/rake</dt>
                  <dd>{mechanism(e())}</dd>
                </div>
                <div>
                  <dt>Variance</dt>
                  <dd>{e().variance.toFixed(3)}</dd>
                </div>
                <div>
                  <dt>Structure</dt>
                  <dd>{e().structure}</dd>
                </div>
              </dl>
            </details>
            <h2>Run it yourself</h2>
            <CopyCommand command={`bodywave run ${e().name}`} />
            <details class="more">
              <summary>Files</summary>
              <ul class="files">
                <For each={e().files}>
                  {(f) => (
                    <li>
                      <a href={`/events/${e().name}/${f.name}`} download>
                        {f.name}
                      </a>
                      <span>{size(f.bytes)}</span>
                    </li>
                  )}
                </For>
              </ul>
            </details>
          </article>
        )
      }}
    </Show>
  )
}
