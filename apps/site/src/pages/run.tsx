import { createSignal, For, Show } from 'solid-js'
import { minWidth } from '../format'
import { call, type Device, type Inverted, type Listed } from '../engine'

const year = () => new Date(Date.now() - 365 * 864e5).toISOString().slice(0, 10)

/** A figure the worker drew, as an image so its markup never reaches the page.
 * It takes the size the SVG declares, as the worked events' figures do. */
function Drawing(props: { svg: string; caption: string }) {
  const head = () => props.svg.slice(0, 400)
  const dimension = (name: string) => Number(new RegExp(`<svg[^>]*\\s${name}="([\\d.]+)"`).exec(head())?.[1])
  return (
    <figure style={{ 'max-width': `${dimension('width')}px` }}>
      <div class="scroll">
        <img
          src={URL.createObjectURL(new Blob([props.svg], { type: 'image/svg+xml' }))}
          width={dimension('width')}
          height={dimension('height')}
          style={{ 'min-width': minWidth(dimension('width')) }}
          alt={props.caption}
        />
      </div>
      <figcaption>{props.caption}</figcaption>
    </figure>
  )
}

function download(text: string, type: string): string {
  return URL.createObjectURL(new Blob([text], { type }))
}

const sleep = (seconds: number) => new Promise((done) => setTimeout(done, seconds * 1000))

/** Runs the inversion for any USGS event in the browser: search the
 * catalogue, pick an event, and the page fetches its stations and records,
 * inverts them and draws the figures. */
export function RunPage() {
  document.title = 'Run an event · bodywave'
  const [from, setFrom] = createSignal(year())
  const [magnitude, setMagnitude] = createSignal(7)
  const [listed, setListed] = createSignal<Listed[]>()
  const [chosen, setChosen] = createSignal<Listed>()
  const [crust, setCrust] = createSignal('')
  const [eventText, setEventText] = createSignal('')
  const [structure, setStructure] = createSignal('')
  const [token, setToken] = createSignal<string>()
  const [device, setDevice] = createSignal<Device>()
  const [result, setResult] = createSignal<Inverted>()
  const [busy, setBusy] = createSignal<string>()
  const [error, setError] = createSignal<string>()

  /** Runs `work` with the busy label showing and any failure reported. */
  async function task(label: string, work: () => Promise<void>) {
    setBusy(label)
    setError(undefined)
    try {
      await work()
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e))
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
      document.getElementById(id)?.scrollIntoView({ behavior: 'smooth', block: 'start' }),
    )

  const pick = (row: Listed) =>
    task(`Preparing ${row.place}`, async () => {
      const made = await call('newEvent', row.id)
      setChosen(row)
      setCrust(made.title)
      setEventText(made.event)
      setStructure(made.structure)
      setResult(undefined)
      reveal('event')
    })

  const run = () =>
    task('Fetching records and inverting', async () => {
      setResult(await call('invert', eventText(), structure(), token()))
      reveal('solution')
    })

  const signIn = () =>
    task('Signing in to EarthScope', async () => {
      const started = await call('loginStart')
      setDevice(started)
      let wait = started.interval
      const deadline = Date.now() + started.expires_in * 1000
      while (Date.now() < deadline) {
        await sleep(wait)
        const polled = await call('loginPoll')
        if ('token' in polled) {
          setToken(polled.token)
          setDevice(undefined)
          return
        }
        if (polled.state === 'slow_down') wait += 5
      }
      setDevice(undefined)
      throw new Error('the EarthScope login code expired')
    })

  return (
    <article>
      <h1>Run an event</h1>
      <p>
        Pick any earthquake in the USGS catalogue with a moment tensor. Your browser fetches the
        stations and records, runs the inversion and draws the figures. Nothing is sent to this
        site. Records come from EarthScope, which asks for a login, or from the other FDSN data
        centres.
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
        <button type="submit" disabled={!!busy()}>
          Search
        </button>
      </form>
      <p class="login">
        <Show
          when={token()}
          fallback={
            <>
              Not signed in to EarthScope.{' '}
              <button type="button" disabled={!!busy()} onClick={signIn}>
                Sign in
              </button>
            </>
          }
        >
          Signed in to EarthScope.
        </Show>
      </p>
      <div class="status">
      <Show when={device()}>
        {(d) => (
          <p class="notice">
            Open <a href={d().address}>{d().address}</a> and confirm the code{' '}
            <strong>{d().code}</strong>.
          </p>
        )}
      </Show>
      <Show when={busy()}>
        {(b) => (
          <p class="notice" role="status">
            {b()}…
          </p>
        )}
      </Show>
      <Show when={error()}>
        {(e) => (
          <p class="error" role="alert">
            {e()}
          </p>
        )}
      </Show>
      </div>
      <Show when={listed()}>
        {(rows) => (
          <Show when={rows().length > 0} fallback={<p>No event matches.</p>}>
            <table class="catalogue">
              <thead>
                <tr>
                  <th>Origin (UTC)</th>
                  <th>Mw</th>
                  <th>Depth</th>
                  <th>Place</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                <For each={rows()}>
                  {(r) => (
                    <tr class={{ chosen: chosen()?.id === r.id }}>
                      <td>{r.when}</td>
                      <td>{r.magnitude.toFixed(1)}</td>
                      <td>{r.depth.toFixed(0)} km</td>
                      <td>{r.place}</td>
                      <td>
                        <button type="button" disabled={!!busy()} onClick={() => pick(r)}>
                          {chosen()?.id === r.id ? 'Chosen' : 'Choose'}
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
      <Show when={chosen()}>
        {(c) => (
          <section id="event">
            <h2>
              M{c().magnitude.toFixed(1)} {c().place}
            </h2>
            <p class="facts">
              {c().when} UTC · depth {c().depth.toFixed(0)} km · {c().latitude.toFixed(2)},{' '}
              {c().longitude.toFixed(2)} · crust model {crust()}
            </p>
            <details>
              <summary>Event file</summary>
              <p>
                The inversion reads this file. Edit it before you run, as you would edit an{' '}
                <code>event.toml</code> for the command.
              </p>
              <textarea
                class="file"
                rows="24"
                spellcheck={false}
                value={eventText()}
                onInput={(e) => setEventText(e.currentTarget.value)}
              />
            </details>
            <p>
              <button type="button" class="primary" disabled={!!busy()} onClick={run}>
                Run the inversion
              </button>{' '}
              <span class="hint">
                It takes a few seconds to a minute, depending on the stations.
                {token() ? '' : ' EarthScope records need you to sign in from 2026-12-15.'}
              </span>
            </p>
          </section>
        )}
      </Show>
      <Show when={result()}>
        {(r) => (
          <>
            <h2 id="solution">Solution</h2>
            <pre class="summary-text">{r().summary}</pre>
            <Drawing svg={r().solution} caption="Moment tensor solution and station map" />
            <Drawing svg={r().fits} caption="Observed and synthetic waveforms" />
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
          </>
        )}
      </Show>
    </article>
  )
}
