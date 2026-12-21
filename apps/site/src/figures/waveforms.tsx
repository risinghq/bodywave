import { createEffect, createSignal, For, Show } from 'solid-js'
import type { Trace, Waveforms } from '../event'

/** A prediction of the records, and the file that holds both. */
export interface Fit {
  label: string
  src: string
  variance: number
}

/** The records beside the fit the reader picks, fetched when this mounts. */
export function Fits(props: { fits: Fit[] }) {
  const [picked, setPicked] = createSignal(0)
  const [attempt, setAttempt] = createSignal(0)
  const [data, setData] = createSignal<{ waveforms: Waveforms; variance: number }>()
  const [failed, setFailed] = createSignal(false)
  const fit = () => props.fits[picked()] ?? props.fits[0]

  createEffect(
    () => ({ fit: fit(), attempt: attempt() }),
    ({ fit: { src, variance } }) => {
      const abort = new AbortController()
      setFailed(false)
      fetch(src, { signal: abort.signal })
        .then((r) => (r.ok ? r.json() : Promise.reject(new Error(String(r.status)))))
        .then(
          (json: Waveforms) => {
            if (!abort.signal.aborted) setData({ waveforms: json, variance })
          },
          () => {
            if (!abort.signal.aborted) setFailed(true)
          },
        )
      return () => abort.abort()
    },
  )

  return (
    <div class="fits">
      <Show when={props.fits.length > 1}>
        <fieldset class="switch">
          <legend>Prediction from</legend>
          <For each={props.fits}>
            {(f, i) => (
              <label>
                <input
                  type="radio"
                  name="fit"
                  checked={picked() === i()}
                  onChange={() => setPicked(i())}
                />
                {f.label}
              </label>
            )}
          </For>
        </fieldset>
      </Show>
      <Show
        when={!failed()}
        fallback={
          <p role="alert">
            The waveforms did not load.{' '}
            <button type="button" class="link" onClick={() => setAttempt(attempt() + 1)}>
              Try again
            </button>
          </p>
        }
      >
        <Show when={data()} fallback={<p class="note">Loading the waveforms…</p>}>
          {(d) => <Traces waveforms={d().waveforms} variance={d().variance} />}
        </Show>
      </Show>
    </div>
  )
}

/** One small chart per record. They are ordered by direction from the epicentre, since
 * stations in nearby directions see the rupture from the same side. */
export function Traces(props: { waveforms: Waveforms; variance: number }) {
  const records = () => props.waveforms.stations.toSorted((a, b) => a.azimuth - b.azimuth)
  const seconds = () =>
    Math.round(Math.max(...records().map((r) => r.observed.length)) * props.waveforms.interval)
  return (
    <>
      <p class="key">
        <span class="observed">Recorded</span>
        <span class="predicted">Predicted</span>
      </p>
      <ul class="traces">
        <For each={records()}>{(r) => <Record trace={r} />}</For>
      </ul>
      <p class="note">
        Each chart covers {seconds()} seconds and is scaled to its own peak, given in micrometres of
        ground movement. Stations run clockwise from north. The part of the waves left unexplained is{' '}
        {props.variance.toFixed(3)}, where 0 is a perfect match.
      </p>
    </>
  )
}

function Record(props: { trace: Trace }) {
  const t = () => props.trace
  const peak = () => t().observed.reduce((a, v) => Math.max(a, Math.abs(v)), 0)
  const tallest = () => t().synthetic.reduce((a, v) => Math.max(a, Math.abs(v)), peak()) || 1
  const line = (values: number[]) =>
    values.map((v, i) => `${i},${(50 - (v / tallest()) * 48).toFixed(1)}`).join(' ')
  return (
    <li>
      <p>
        <strong>{t().name}</strong>
        <span>{t().distance.toFixed(0)}°</span>
        <span>{peak() < 10 ? peak().toFixed(1) : peak().toFixed(0)} µm</span>
      </p>
      <svg
        viewBox={`0 0 ${t().observed.length - 1} 100`}
        preserveAspectRatio="none"
        role="img"
        aria-label={`${t().name}, recorded and predicted`}
      >
        <polyline class="observed" points={line(t().observed)} />
        <polyline class="predicted" points={line(t().synthetic)} />
      </svg>
    </li>
  )
}
