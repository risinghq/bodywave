import { useLocation, useParams } from '@solidjs/router'
import { createEffect, createMemo, createSignal, For, Show, untrack } from 'solid-js'
import { Account } from '../account'
import { freshToken, type Problem, signIn, signOut } from '../earthscope'
import { explain, type Explained } from '../errors'
import type { Solution, Waveforms } from '../event'
import { call, invert, type Inverted, type NewEvent } from '../engine'
import { Failure } from '../failure'
import { SolutionFigures } from '../figures/solution'
import { Traces } from '../figures/waveforms'
import { FileRow } from '../files'

/** The stages the worker reports, in the order it reports them. */
const STAGES = [
  ['stations', 'Stations'],
  ['records', 'Records'],
  ['waveforms', 'Waveforms'],
  ['green', 'Green functions'],
  ['invert', 'Inversion'],
] as const

type Mark = 'waiting' | 'working' | 'done' | 'failed'

const MARKS: Record<Mark, string> = { waiting: '·', working: '…', done: '✓', failed: '✗' }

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

function Figures(props: { result: Inverted }) {
  const solution = createMemo(() => JSON.parse(props.result.json) as Solution)
  const waveforms = createMemo(() => JSON.parse(props.result.waveforms) as Waveforms)
  return (
    <>
      <SolutionFigures solution={solution()} />
      <details class="more">
        <summary>How well the waves fit</summary>
        <Traces waveforms={waveforms()} variance={solution().variance} />
      </details>
    </>
  )
}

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

export function RunPage() {
  const params = useParams()
  const location = useLocation<{ text: string; problem: Problem }>()
  const [problem, setProblem] = createSignal<Problem>()
  const [made, setMade] = createSignal<NewEvent>()
  const [eventText, setEventText] = createSignal('')
  const [structure, setStructure] = createSignal('')
  const [result, setResult] = createSignal<Inverted>()
  const [busy, setBusy] = createSignal<string>()
  const [error, setError] = createSignal<Explained>()
  const [stage, setStage] = createSignal<string>()
  let again = () => {}

  createEffect(
    () => params.id!,
    (id) => {
      document.title = `Event ${id} · bodywave`
      setMade(undefined)
      setResult(undefined)
      setStage(undefined)
      setError(undefined)
      setProblem(untrack(() => location.state?.problem))
      prepare(id)
    },
  )

  async function task(label: string, work: () => Promise<void>) {
    again = () => task(label, work)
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

  /** Waits a frame, since the page draws the element after the state changes. */
  const reveal = (id: string) =>
    requestAnimationFrame(() =>
      document.getElementById(id)?.scrollIntoView({
        behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth',
        block: 'start',
      }),
    )

  const prepare = (id: string) => {
    const edited = untrack(() => location.state?.text)
    return task(`Preparing ${id}`, async () => {
      const prepared = await call('newEvent', id)
      setMade(prepared)
      setEventText(edited ?? prepared.event)
      setStructure(prepared.structure)
    })
  }

  const run = () =>
    task('Running the inversion', async () => {
      setResult(undefined)
      setStage(STAGES[0][0])
      setProblem(undefined)
      const { token, problem } = await freshToken()
      if (problem) setProblem(problem)
      setResult(await invert(eventText(), structure(), token, setStage))
      reveal('solution')
    })

  const attempt = (work: Promise<void>, failed: Problem) => {
    setProblem(undefined)
    return work.catch((e) => {
      console.info(e)
      setProblem(failed)
    })
  }
  const startSignIn = () => attempt(signIn({ event: params.id!, text: eventText() }), 'unopened')
  const startSignOut = () => attempt(signOut(), 'kept')

  const mark = (index: number): Mark => {
    if (result()) return 'done'
    const at = STAGES.findIndex(([name]) => name === stage())
    if (at < 0 || index > at) return 'waiting'
    if (index < at) return 'done'
    return error() ? 'failed' : 'working'
  }

  return (
    <article>
      <p class="back">
        <a href="/">Find another earthquake</a>
      </p>
      <h1>{made() ? `Magnitude ${made()!.magnitude.toFixed(1)} earthquake` : `Event ${params.id}`}</h1>
      <Show when={made()}>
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
        <Account problem={problem()} signIn={startSignIn} signOut={startSignOut} />
      </Show>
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
      <div class="status">
        <Show when={busy()}>
          {(b) => (
            <p class="notice" role="status">
              {b()}…
            </p>
          )}
        </Show>
        <Show when={error()}>
          {(e) => <Failure error={e()} again={() => again()} signIn={startSignIn} />}
        </Show>
      </div>
      <Show when={made()}>
        {(c) => (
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
        )}
      </Show>
      <Show when={result()}>
        {(r) => (
          <>
            <h2 id="solution">Result</h2>
            <Figures result={r()} />
            <details class="more">
              <summary>Numbers</summary>
              <pre class="summary-text">{r().summary}</pre>
            </details>
            <details class="more">
              <summary>Download</summary>
              <ul class="files">
                <FileRow name="solution.json" href={download(r().json, 'application/json')} />
                <FileRow name="solution.xml" href={download(r().quakeml, 'application/xml')} />
              </ul>
            </details>
            <h2>Next</h2>
            <p>
              Run it again on your machine with the command line. It writes the same files and the
              slip figures.
            </p>
            <CopyCommand command={`bodywave run ${params.id}`} />
            <p>
              <a href="https://github.com/risinghq/bodywave/releases">Download the viewer</a> to
              open the solution in 3D.
            </p>
          </>
        )}
      </Show>
    </article>
  )
}
