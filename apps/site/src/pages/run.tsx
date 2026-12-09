import { createSignal, For, Show } from 'solid-js'
import { call, type Device, type Inverted, type Listed } from '../engine'

const year = () => new Date(Date.now() - 365 * 864e5).toISOString().slice(0, 10)

/** An SVG the worker drew, as an image so its markup never reaches the page. */
function svgUrl(svg: string): string {
  return URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' }))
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
  const [title, setTitle] = createSignal<string>()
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

  const pick = (id: string) =>
    task(`Preparing ${id}`, async () => {
      const made = await call('newEvent', id)
      setTitle(made.title)
      setEventText(made.event)
      setStructure(made.structure)
      setResult(undefined)
    })

  const run = () =>
    task('Fetching records and inverting', async () => {
      setResult(await call('invert', eventText(), structure(), token()))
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
      <Show when={device()}>
        {(d) => (
          <p class="notice">
            Open <a href={d().address}>{d().address}</a> and confirm the code{' '}
            <strong>{d().code}</strong>.
          </p>
        )}
      </Show>
      <Show when={busy()}>{(b) => <p class="notice">{b()}…</p>}</Show>
      <Show when={error()}>{(e) => <p class="error">{e()}</p>}</Show>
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
                    <tr>
                      <td>{r.when}</td>
                      <td>{r.magnitude.toFixed(1)}</td>
                      <td>{r.depth.toFixed(0)} km</td>
                      <td>{r.place}</td>
                      <td>
                        <button type="button" disabled={!!busy()} onClick={() => pick(r.id)}>
                          Choose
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
      <Show when={title()}>
        {(t) => (
          <>
            <h2>{t()}</h2>
            <p>
              This is the event file the inversion reads. Edit it before you run, as you would
              edit an <code>event.toml</code> for the command.
            </p>
            <textarea
              class="file"
              rows="24"
              spellcheck={false}
              value={eventText()}
              onInput={(e) => setEventText(e.currentTarget.value)}
            />
            <p>
              <button type="button" disabled={!!busy()} onClick={run}>
                Run the inversion
              </button>
            </p>
          </>
        )}
      </Show>
      <Show when={result()}>
        {(r) => (
          <>
            <h2>Solution</h2>
            <pre class="summary-text">{r().summary}</pre>
            <figure>
              <div class="scroll">
                <img src={svgUrl(r().solution)} alt="Moment tensor solution and station map" />
              </div>
              <figcaption>Moment tensor solution and station map</figcaption>
            </figure>
            <figure>
              <div class="scroll">
                <img src={svgUrl(r().fits)} alt="Observed and synthetic waveforms" />
              </div>
              <figcaption>Observed and synthetic waveforms</figcaption>
            </figure>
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
