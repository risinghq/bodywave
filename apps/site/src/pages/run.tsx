import { useNavigate, useParams } from '@solidjs/router'
import { createEffect, createSignal, For, Show } from 'solid-js'
import { explain, type Explained } from '../errors'
import { ImageFigure } from '../figure'
import { call, invert, type Inverted, type Listed, type NewEvent } from '../engine'

const year = () => new Date(Date.now() - 365 * 864e5).toISOString().slice(0, 10)

/** The stages the worker reports, in the order it reports them. */
const STAGES = [
  ['stations', 'Stations'],
  ['records', 'Records'],
  ['waveforms', 'Waveforms'],
  ['green', 'Green functions'],
  ['invert', 'Inversion'],
  ['figures', 'Figures'],
] as const

type Mark = 'waiting' | 'working' | 'done' | 'failed'

const MARKS: Record<Mark, string> = { waiting: '·', working: '…', done: '✓', failed: '✗' }

/** One line on an event, read from the event file the worker wrote. */
function describe(toml: string): string {
  const field = (key: string) => new RegExp(`^${key}\\s*=\\s*"?([^"\\n]+)"?`, 'm').exec(toml)?.[1]
  const origin = field('origin')
  const latitude = Number(field('latitude'))
  const longitude = Number(field('longitude'))
  const depth = Number(field('depth'))
  if (!origin || Number.isNaN(latitude) || Number.isNaN(longitude)) return ''
  const when = `${origin.slice(0, 10)} ${origin.slice(11, 16)} UTC`
  const at = `${Math.abs(latitude).toFixed(2)}° ${latitude < 0 ? 'S' : 'N'}, ${Math.abs(longitude).toFixed(2)}° ${longitude < 0 ? 'W' : 'E'}`
  return `${when} · ${depth.toFixed(0)} km deep · ${at}`
}

/** A figure the worker drew, as an image so its markup never reaches the page.
 * It takes the size the SVG declares, as the worked events' figures do. */
function Drawing(props: { svg: string; title: string; caption: string }) {
  const head = () => props.svg.slice(0, 400)
  const dimension = (name: string) => Number(new RegExp(`<svg[^>]*\\s${name}="([\\d.]+)"`).exec(head())?.[1])
  return (
    <ImageFigure
      src={URL.createObjectURL(new Blob([props.svg], { type: 'image/svg+xml' }))}
      width={dimension('width')}
      height={dimension('height')}
      title={props.title}
      caption={props.caption}
    />
  )
}

/** A command with a button that copies it and says so for 1.5 s. */
export function CopyCommand(props: { command: string }) {
  const [copied, setCopied] = createSignal(false)
  const copy = async () => {
    await navigator.clipboard.writeText(props.command)
    setCopied(true)
    setTimeout(() => setCopied(false), 1500)
  }
  return (
    <p class="command">
      <code>{props.command}</code>
      <button type="button" onClick={copy}>
        {copied() ? '✓ Copied' : 'Copy'}
      </button>
    </p>
  )
}

function download(text: string, type: string): string {
  return URL.createObjectURL(new Blob([text], { type }))
}

/** The front page. Inverts any USGS event in the browser: search the
 * catalogue, pick an event, and the page fetches its stations and records,
 * inverts them and draws the figures. */
export function RunPage() {
  const params = useParams()
  const navigate = useNavigate()
  const [from, setFrom] = createSignal(year())
  const [magnitude, setMagnitude] = createSignal(7)
  const [listed, setListed] = createSignal<Listed[]>()
  const [made, setMade] = createSignal<NewEvent>()
  const [eventText, setEventText] = createSignal('')
  const [structure, setStructure] = createSignal('')
  const [result, setResult] = createSignal<Inverted>()
  const [busy, setBusy] = createSignal<string>()
  const [error, setError] = createSignal<Explained>()
  const [stage, setStage] = createSignal<string>()

  createEffect(
    () => params.id,
    (id) => {
      document.title = id ? `Event ${id} · bodywave` : 'Find an earthquake · bodywave'
      setMade(undefined)
      setResult(undefined)
      setStage(undefined)
      setError(undefined)
      if (id) prepare(id)
    },
  )

  /** Runs `work` with the busy label showing and any failure reported. */
  async function task(label: string, work: () => Promise<void>) {
    setBusy(label)
    setError(undefined)
    try {
      await work()
    } catch (e) {
      setError(explain(e instanceof Error ? e.message : String(e)))
    } finally {
      setBusy(undefined)
    }
  }

  const find = () =>
    task('Searching USGS', async () => {
      setListed(await call('search', from(), magnitude(), 50))
    })

  /** Scrolls to the element once the page has drawn it. */
  const reveal = (id: string) =>
    requestAnimationFrame(() =>
      document.getElementById(id)?.scrollIntoView({
        behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth',
        block: 'start',
      }),
    )

  const prepare = (id: string) =>
    task(`Preparing ${id}`, async () => {
      const prepared = await call('newEvent', id)
      setMade(prepared)
      setEventText(prepared.event)
      setStructure(prepared.structure)
    })

  const run = () =>
    task('Running the inversion', async () => {
      setResult(undefined)
      setStage(STAGES[0][0])
      setResult(await invert(eventText(), structure(), setStage))
      reveal('solution')
    })

  /** One stage's mark: those before the reported one are done, and a failure
   * stops at the stage that was running. */
  const mark = (index: number): Mark => {
    if (result()) return 'done'
    const at = STAGES.findIndex(([name]) => name === stage())
    if (at < 0 || index > at) return 'waiting'
    if (index < at) return 'done'
    return error() ? 'failed' : 'working'
  }

  return (
    <article>
      <Show when={!params.id}>
      <h1>Find an earthquake</h1>
      <p>
        Pick an earthquake from the USGS catalogue. Your browser fetches its records, works out
        how the fault slipped and draws the figures. Nothing is sent to this site and no account
        is needed. EarthScope serves the records, up to 1 GiB a day for each
        network address.
      </p>
      <form
        class="controls"
        onSubmit={(e) => {
          e.preventDefault()
          find()
        }}
      >
        <label>
          From
          <input type="date" value={from()} onInput={(e) => setFrom(e.currentTarget.value)} />
        </label>
        <label>
          Magnitude at least
          <input
            type="number"
            min="5"
            max="10"
            step="0.1"
            value={magnitude()}
            onInput={(e) => setMagnitude(Number(e.currentTarget.value))}
          />
        </label>
        <button type="submit" class="primary" disabled={!!busy()}>
          Search
        </button>
      </form>
      </Show>
      <div class="status">
      <Show when={busy()}>
        {(b) => (
          <p class="notice" role="status">
            {b()}…
          </p>
        )}
      </Show>
      <Show when={error()}>
        {(e) => (
          <div class="error" role="alert">
            <p>{e().message}</p>
            <Show when={e().message !== e().detail}>
              <details>
                <summary>Details</summary>
                <p>{e().detail}</p>
              </details>
            </Show>
          </div>
        )}
      </Show>
      </div>
      <Show when={!params.id && listed()}>
        {(rows) => (
          <Show when={rows().length > 0} fallback={<p>No earthquake matches. Lower the magnitude or pick an earlier date.</p>}>
            <table class="catalogue">
              <thead>
                <tr>
                  <th>Origin (UTC)</th>
                  <th>Mw</th>
                  <th>Depth</th>
                  <th>Place</th>
                  <th>
                    <span class="visually-hidden">Open</span>
                  </th>
                </tr>
              </thead>
              <tbody>
                <For each={rows()}>
                  {(r) => (
                    <tr>
                      <td>{r.when}</td>
                      <td>{r.magnitude.toFixed(1)}</td>
                      <td>{r.depth.toFixed(0)} km</td>
                      <td>{r.place}</td>
                      <td>
                        <button
                          type="button"
                          disabled={!!busy()}
                          aria-label={`Open ${r.place}`}
                          onClick={() => navigate(`/run/${r.id}`)}
                        >
                          Open
                        </button>
                      </td>
                    </tr>
                  )}
                </For>
              </tbody>
            </table>
          </Show>
        )}
      </Show>
      <Show when={params.id ? made() : undefined}>
        {(c) => (
          <section id="event">
            <p class="back">
              <a href="/">Find another earthquake</a>
            </p>
            <h1>Magnitude {c().magnitude.toFixed(1)} earthquake</h1>
            <p class="facts">{describe(eventText())}</p>
            <p>
              <button type="button" class="primary" disabled={!!busy()} onClick={run}>
                Analyse this earthquake
              </button>
            </p>
            <p class="hint">
              Takes a few seconds to a minute. It works out how the fault slipped.{' '}
              <a href="/yauca-2024">See a finished example</a>.
            </p>
            <details class="more">
              <summary>Advanced</summary>
              <p class="facts">Crust model: {c().title}</p>
              <p>
                The analysis reads this event file. Edit it before you run, as you would edit an{' '}
                <code>event.toml</code> for the command.
              </p>
              <textarea
                class="file"
                aria-label="Event file"
                rows="12"
                spellcheck={false}
                value={eventText()}
                onInput={(e) => setEventText(e.currentTarget.value)}
              />
            </details>
            <Show when={stage()}>
              <ol class="stages" aria-label="Progress">
                <For each={STAGES}>
                  {([, label], i) => (
                    <li class={mark(i())}>
                      <span aria-hidden="true">{MARKS[mark(i())]}</span> {label}
                      <span class="visually-hidden"> {mark(i())}</span>
                    </li>
                  )}
                </For>
              </ol>
            </Show>
          </section>
        )}
      </Show>
      <Show when={result()}>
        {(r) => (
          <>
            <h2 id="solution">Result</h2>
            <Drawing
              svg={r().solution}
              title="Moment tensor solution"
              caption="Top: the moment released over time, and the fault grid. Below: how the fault moved in each part of the rupture, and in total."
            />
            <details class="more">
              <summary>How well the waves fit</summary>
              <Drawing
                svg={r().fits}
                title="Observed and synthetic waveforms"
                caption="Black is what each station recorded. Red is what the solution predicts."
              />
            </details>
            <details class="more">
              <summary>Numbers</summary>
              <pre class="summary-text">{r().summary}</pre>
            </details>
            <details class="more">
              <summary>Download</summary>
              <ul class="files">
                <li>
                  <a href={download(r().json, 'application/json')} download="solution.json">
                    solution.json
                  </a>
                </li>
                <li>
                  <a href={download(r().quakeml, 'application/xml')} download="solution.xml">
                    solution.xml
                  </a>
                </li>
              </ul>
            </details>
            <Show when={params.id}>
              <h2>Next</h2>
              <p>
                Run it again on your machine with the command line. It writes the same files and
                the slip figures.
              </p>
              <CopyCommand command={`bodywave run ${params.id}`} />
              <p>
                <a href="https://github.com/risinghq/bodywave/releases">Download the viewer</a> to
                open the solution in 3D.
              </p>
            </Show>
          </>
        )}
      </Show>
    </article>
  )
}
