import { useLocation } from '@solidjs/router'
import { createEffect, createSignal, For, Show } from 'solid-js'
import { explain, type Explained } from '../errors'
import type { Entry, Result } from '../event'
import { Failure } from '../failure'
import { SlipRate } from '../figures/moment-rate'
import { SlipMap } from '../figures/slip'
import { SolutionFigures } from '../figures/solution'
import { Fits } from '../figures/waveforms'
import { FileRow } from '../files'
import { mechanism, moment, origin, place, ranges, size } from '../format'
import { large, selected, worked } from '../selected'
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

const fileOf = (entry: Entry, name: string) => `/events/${entry.name}/${name}`

/** Reads the event's solution, and its slip model when it has one. */
async function load(entry: Entry, signal: AbortSignal): Promise<Result> {
  const json = async (name: string) => {
    const response = await fetch(fileOf(entry, name), { signal })
    if (!response.ok) throw new Error(`${name}: http status: ${response.status}`)
    return response.json()
  }
  const [solution, slip] = await Promise.all([
    json('solution.json'),
    entry.files.some((f) => f.name === 'slip.json') ? json('slip.json') : undefined,
  ])
  return { solution, slip }
}

/** The page opens on the slip when the event has it, else on the subevents. */
function Lead(props: { result: Result }) {
  return (
    <Show
      when={props.result.slip}
      fallback={<SolutionFigures solution={props.result.solution} />}
    >
      {(slip) => (
        <>
          <div class="surface pieces">
            <SlipMap slip={slip()} />
            <SlipRate slip={slip()} />
          </div>
          <p class="note">
            The slip model is a separate fit to the same waves, so its numbers can differ from
            those above: Mw {slip().magnitude.toFixed(1)}, variance {slip().variance.toFixed(3)}.
          </p>
          <details class="more">
            <summary>Subevents and stations</summary>
            <SolutionFigures solution={props.result.solution} />
          </details>
        </>
      )}
    </Show>
  )
}

/** The waveforms, fetched the first time the reader opens them. */
function Waves(props: { entry: Entry; result: Result }) {
  const [opened, setOpened] = createSignal(false)
  const fits = () => {
    const { solution, slip } = props.result
    const subevents = {
      label: 'Subevents',
      src: fileOf(props.entry, 'waveforms.json'),
      variance: solution.variance,
    }
    if (!slip) return [subevents]
    return [
      subevents,
      {
        label: 'Slip model',
        src: fileOf(props.entry, 'slip-waveforms.json'),
        variance: slip.variance,
      },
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

/** The solution's numbers and figures, once its files arrive. */
function Body(props: { entry: Entry }) {
  const [result, setResult] = createSignal<Result>()
  const [error, setError] = createSignal<Explained>()
  const [attempt, setAttempt] = createSignal(0)

  createEffect(
    () => ({ entry: props.entry, attempt: attempt() }),
    ({ entry }) => {
      const abort = new AbortController()
      setError(undefined)
      load(entry, abort.signal).then(setResult, (e: unknown) => {
        if (!abort.signal.aborted) setError(explain(e instanceof Error ? e.message : String(e)))
      })
      return () => abort.abort()
    },
  )

  return (
    <Show
      when={result()}
      fallback={
        <div class="status">
          <Show
            when={error()}
            fallback={
              <p class="notice" role="status">
                Loading the solution…
              </p>
            }
          >
            {(e) => <Failure error={e()} again={() => setAttempt(attempt() + 1)} />}
          </Show>
        </div>
      }
    >
      {(r) => (
        <>
          <dl class="stats">
            <Stat label="Magnitude" value={`Mw ${r().solution.magnitude.toFixed(1)}`} />
            <Stat label="Depth" value={`${r().solution.event.depth} km`} />
            <Stat label="Moment" value={moment(r().solution.mechanism)} />
            <Stat label="Variance" value={r().solution.variance.toFixed(3)} />
            <Stat label="Strike/dip/rake" value={mechanism(r().solution.mechanism)} />
            <Stat label="Structure" value={ranges(r().solution.structure)} />
          </dl>
          <Lead result={r()} />
          <Waves entry={props.entry} result={r()} />
        </>
      )}
    </Show>
  )
}

/** The events before and after this one in its own list. */
function Neighbours(props: { entry: Entry }) {
  const list = () => (props.entry.worked ? worked : large)
  const index = () => list().indexOf(props.entry)
  const before = () => list()[index() - 1]
  const after = () => list()[index() + 1]
  return (
    <nav class="neighbours" aria-label="Other events">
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
            {origin(e)} · {place(e)} · USGS lists Mw {e.usgs.magnitude.toFixed(1)}
          </p>
          <Show when={!e.worked}>
            <p class="note">
              Run with the settings <code>bodywave new</code> writes, not tuned by hand.
            </p>
          </Show>
          <Body entry={e} />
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
                    href={fileOf(e, f.name)}
                    size={size(f.bytes)}
                  />
                )}
              </For>
            </ul>
          </details>
          <h2>Run it yourself</h2>
          <CopyCommand command={`bodywave run ${e.worked ? e.name : e.usgs.id}`} />
          <Neighbours entry={e} />
        </article>
      )}
    </Show>
  )
}
