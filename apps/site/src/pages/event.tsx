import { useLocation } from '@solidjs/router'
import { createEffect, createSignal, For, Show } from 'solid-js'
import events from 'virtual:events'
import type { Event } from '../event'
import { SlipRate } from '../figures/moment-rate'
import { SlipMap } from '../figures/slip'
import { SolutionFigures } from '../figures/solution'
import { Fits } from '../figures/waveforms'
import { FileRow } from '../files'
import { mechanism, moment, origin, place, ranges, size } from '../format'
import { selected } from '../selected'
import { Missing } from './missing'
import { CopyCommand } from './run'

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

/** The page opens on the slip when the event has it, else on the subevents. */
function Lead(props: { event: Event }) {
  return (
    <Show when={props.event.slip} fallback={<SolutionFigures solution={props.event} />}>
      {(slip) => (
        <>
          <div class="surface pieces">
            <SlipMap slip={slip()} />
            <SlipRate slip={slip()} />
          </div>
          <p class="note">
            The slip model is a separate fit to the same waves. It gives Mw{' '}
            {slip().magnitude.toFixed(1)} with a variance of {slip().variance.toFixed(3)}, so it
            differs from the subevent solution above.
          </p>
          <details class="more">
            <summary>Subevents and stations</summary>
            <SolutionFigures solution={props.event} />
          </details>
        </>
      )}
    </Show>
  )
}

/** The waveforms, fetched the first time the reader opens them. */
function Waves(props: { event: Event }) {
  const [opened, setOpened] = createSignal(false)
  const fits = () => {
    const at = (name: string) => `/events/${props.event.name}/${name}`
    const subevents = {
      label: 'Subevents',
      src: at('waveforms.json'),
      variance: props.event.variance,
    }
    const slip = props.event.slip
    if (!slip) return [subevents]
    return [
      subevents,
      { label: 'Slip model', src: at('slip-waveforms.json'), variance: slip.variance },
    ]
  }
  return (
    <details class="more" onToggle={(ev) => ev.currentTarget.open && setOpened(true)}>
      <summary>How well the waves fit</summary>
      <Show when={opened()}>
        <Fits fits={fits()} />
      </Show>
    </details>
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
      <Show when={before()}>
        {(e) => (
          <a href={`/${e().name}`} rel="prev">
            <span>Previous</span>
            {e().event.title}
          </a>
        )}
      </Show>
      <Show when={after()}>
        {(e) => (
          <a href={`/${e().name}`} rel="next">
            <span>Next</span>
            {e().event.title}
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
    () => event()?.event.title,
    (title) => {
      document.title = title ? `${title} · bodywave` : 'Not found · bodywave'
    },
  )
  return (
    // Keyed, so a section opened on one event does not stay open on the next.
    <Show when={event()} keyed fallback={<Missing />}>
      {(e) => (
        <article>
          <h1>{e.event.title}</h1>
          <p class="facts">
            {origin(e)} · {place(e)}
          </p>
          <dl class="stats">
            <Stat label="Magnitude" value={`Mw ${e.magnitude.toFixed(1)}`} />
            <Stat label="Depth" value={`${e.event.depth} km`} />
            <Stat label="Moment" value={moment(e.mechanism)} />
            <Stat label="Variance" value={e.variance.toFixed(3)} />
            <Stat label="Strike/dip/rake" value={mechanism(e.mechanism)} />
            <Stat label="Structure" value={ranges(e.structure)} />
          </dl>
          <Lead event={e} />
          <Waves event={e} />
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
          <details class="more">
            <summary>Files</summary>
            <ul class="files">
              <For each={e.files}>
                {(f) => (
                  <FileRow
                    name={f.name}
                    href={`/events/${e.name}/${f.name}`}
                    size={size(f.bytes)}
                  />
                )}
              </For>
            </ul>
          </details>
          <h2>Run it yourself</h2>
          <CopyCommand command={`bodywave run ${e.name}`} />
          <Neighbours name={e.name} />
        </article>
      )}
    </Show>
  )
}
