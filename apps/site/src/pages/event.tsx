import { useLocation } from '@solidjs/router'
import { createEffect, For, Show } from 'solid-js'
import events from 'virtual:events'
import type { Event, Figure } from '../event'
import { mechanism, minWidth, moment, origin, place, size } from '../format'
import { Pieces } from '../pieces'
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

/** Terms the figures use, in the order a reader meets them. */
const TERMS: [string, string][] = [
  ['Moment', 'The size of the earthquake. Magnitude is a log scale of it.'],
  [
    'Subevent',
    'One patch of the fault that slipped. The solution splits the rupture into a few of them.',
  ],
  [
    'Beach ball',
    'The fault orientation seen from above. The shaded parts are where the first wave pushes.',
  ],
  [
    'Variance',
    'How far the predicted waves are from the recorded ones. Lower is a closer match.',
  ],
]

function Drawing(props: { event: Event; figure: Figure; number: number }) {
  if (props.figure.name === 'solution.svg') {
    return (
      <figure class="solution">
        <Pieces event={props.event} />
        <figcaption>
          <span class="label">Fig. {props.number}</span>
          The solution, drawn from <a href={`/events/${props.event.name}/solution.json`}>solution.json</a>.
          The crate's own image is <a href={`/events/${props.event.name}/solution.svg`}>solution.svg</a>.
        </figcaption>
      </figure>
    )
  }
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
      <figcaption>
        <span class="label">Fig. {props.number}</span>
        {HINTS[props.figure.name]}
      </figcaption>
    </figure>
  )
}

/** Figures the reader opens on demand; `first` is the number of the first. */
function More(props: { event: Event; title: string; names: string[]; first: number }) {
  const figures = () => props.names.flatMap((n) => find(props.event, n) ?? [])
  return (
    <Show when={figures().length > 0}>
      <details class="more">
        <summary>{props.title}</summary>
        <For each={figures()}>
          {(f, i) => <Drawing event={props.event} figure={f} number={props.first + i()} />}
        </For>
      </details>
    </Show>
  )
}

function Stat(props: { label: string; value: string }) {
  return (
    <div>
      <dt>{props.label}</dt>
      <dd>{props.value}</dd>
    </div>
  )
}

/** The events before and after this one in the sidebar's order. */
function Neighbours(props: { name: string }) {
  const index = () => events.findIndex((e) => e.name === props.name)
  const before = () => events[index() - 1]
  const after = () => events[index() + 1]
  return (
    <nav class="neighbours" aria-label="Other worked events">
      <Show when={before()} fallback={<span />}>
        {(e) => (
          <a href={`/${e().name}`} rel="prev">
            <span class="label">Previous</span>
            {e().title}
          </a>
        )}
      </Show>
      <Show when={after()}>
        {(e) => (
          <a href={`/${e().name}`} rel="next">
            <span class="label">Next</span>
            {e().title}
          </a>
        )}
      </Show>
    </nav>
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
            <div class="head">
              <h1>{e().title}</h1>
              <p class="facts">
                {origin(e())} · {place(e())}
              </p>
              <dl class="stats">
                <Stat label="Magnitude" value={`Mw ${e().magnitude.toFixed(1)}`} />
                <Stat label="Depth" value={`${e().depth} km`} />
                <Stat label="Moment" value={moment(e())} />
                <Stat label="Variance" value={e().variance.toFixed(3)} />
              </dl>
            </div>
            <Show when={lead()}>{(f) => <Drawing event={e()} figure={f()} number={1} />}</Show>
            <Show when={leadName() === 'slip.svg'}>
              <More
                event={e()}
                title="Moment tensor and stations"
                names={['solution.svg']}
                first={2}
              />
            </Show>
            <More
              event={e()}
              title="How well the waves fit"
              names={['waveforms.svg', 'slip-waveforms.svg']}
              first={leadName() === 'slip.svg' ? 3 : 2}
            />
            <details class="more">
              <summary>More numbers</summary>
              <dl class="summary">
                <Stat label="Strike/dip/rake" value={mechanism(e())} />
                <Stat label="Structure" value={e().structure} />
              </dl>
            </details>
            <details class="more">
              <summary>Terms in the figures</summary>
              <dl class="terms">
                <For each={TERMS}>
                  {([term, meaning]) => (
                    <div>
                      <dt>{term}</dt>
                      <dd>{meaning}</dd>
                    </div>
                  )}
                </For>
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
            <Neighbours name={e().name} />
          </article>
        )
      }}
    </Show>
  )
}
