import { createSignal, For, Show } from 'solid-js'
import { minWidth } from '../format'
import { call, type Inverted, type Listed } from '../engine'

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

  return (
    <article>
      <h1>Run an event</h1>
      <p>
        Pick any earthquake in the USGS catalogue with a moment tensor. Your browser fetches the
        stations and records, runs the inversion and draws the figures. Nothing is sent to this
        site. Records come from EarthScope, which asks for a token, or from the other FDSN data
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
      <details class="login">
        <summary>{token() ? 'EarthScope token set' : 'EarthScope records need a token'}</summary>
        <p>
          EarthScope refuses anonymous record requests from 2026-12-15, and its login service does
          not answer a browser page, so this page cannot sign you in. Sign in with the{' '}
          <a href="https://docs.earthscope.org/projects/CLI">EarthScope CLI</a> (<code>es login</code>
          ), then paste the output of <code>es user get-access-token</code> here. The token stays in
          this tab and expires within hours. The desktop viewer and <code>bodywave</code> sign in on
          their own.
        </p>
        <input
          type="password"
          autocomplete="off"
          placeholder="EarthScope access token"
          value={token() ?? ''}
          onInput={(e) => setToken(e.currentTarget.value.trim() || undefined)}
        />
      </details>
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
                {token() ? '' : ' EarthScope records need a token from 2026-12-15.'}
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
