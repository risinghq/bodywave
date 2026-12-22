import { createEffect, createSignal, For, Show } from 'solid-js'
import { explain, type Explained } from '../errors'
import { Failure } from '../failure'
import { origin } from '../format'
import { large, pathOf } from '../selected'
import { type Listed, RECENT, RECENT_MAGNITUDE, search, yearAgo } from '../usgs'

/** The list the site keeps ready, so a visit does not reach USGS. */
async function ready(): Promise<Listed[]> {
  const response = await fetch(RECENT)
  if (!response.ok) throw new Error(await response.text())
  return response.json()
}

/** The front page: a year of large earthquakes, and a search for others. */
export function FindPage() {
  const [from, setFrom] = createSignal(yearAgo())
  const [magnitude, setMagnitude] = createSignal(RECENT_MAGNITUDE)
  const [listed, setListed] = createSignal<Listed[]>()
  const [busy, setBusy] = createSignal(false)
  const [error, setError] = createSignal<Explained>()
  let again = () => {}

  async function show(list: () => Promise<Listed[]>) {
    again = () => void show(list)
    setBusy(true)
    setError(undefined)
    try {
      setListed(await list())
    } catch (e) {
      setListed(undefined)
      setError(explain(e instanceof Error ? e.message : String(e)))
    } finally {
      setBusy(false)
    }
  }

  createEffect(
    () => undefined,
    () => {
      document.title = 'Find an earthquake · bodywave'
      void show(ready)
    },
  )

  return (
    <article>
      <h1>Find an earthquake</h1>
      <p>
        Pick an earthquake from the USGS catalogue. Your browser fetches its records, works out how
        the fault slipped and draws the figures. Nothing is sent to this site and no account is
        needed. EarthScope serves the records, up to 1 GiB a day for each network address.
      </p>
      <form
        class="controls"
        onSubmit={(e) => {
          e.preventDefault()
          void show(() => search(from(), magnitude()))
        }}
      >
        <label>
          From
          <input
            type="date"
            required
            value={from()}
            onInput={(e) => setFrom(e.currentTarget.value)}
          />
        </label>
        <label>
          Magnitude at least
          <input
            type="number"
            required
            min="5"
            max="10"
            step="0.1"
            value={magnitude()}
            onInput={(e) => setMagnitude(Number(e.currentTarget.value))}
          />
        </label>
        <button type="submit" class="primary" disabled={busy()}>
          Search
        </button>
      </form>
      <div class="status">
        <Show when={busy()}>
          <p class="notice" role="status">
            Searching USGS…
          </p>
        </Show>
        <Show when={error()}>{(e) => <Failure error={e()} again={() => again()} />}</Show>
      </div>
      <Show when={listed()}>{(rows) => <Results rows={rows()} />}</Show>
      <Large />
    </article>
  )
}

/** The large earthquakes the site has already run. */
function Large() {
  return (
    <>
      <h2>Large earthquakes since 2000</h2>
      <p>
        These are already worked out, so they open at once. Our magnitude comes from the body waves
        alone. It reads low for the longest ruptures.
      </p>
      <table class="catalogue">
        <thead>
          <tr>
            <th>Earthquake</th>
            <th>Origin (UTC)</th>
            <th>Our Mw</th>
            <th>USGS Mw</th>
          </tr>
        </thead>
        <tbody>
          <For each={large}>
            {(e) => (
              <tr>
                <td>
                  <a href={`/${e.name}`}>{e.event.title}</a>
                </td>
                <td>{origin(e).replace(' UTC', '')}</td>
                <td data-label="Ours">{e.magnitude.toFixed(1)}</td>
                <td data-label="USGS">{e.usgs.magnitude.toFixed(1)}</td>
              </tr>
            )}
          </For>
        </tbody>
      </table>
    </>
  )
}

function Results(props: { rows: Listed[] }) {
  return (
    <Show
      when={props.rows.length > 0}
      fallback={<p>No earthquake matches. Lower the magnitude or pick an earlier date.</p>}
    >
      <table class="catalogue">
        <thead>
          <tr>
            <th>Place</th>
            <th>Origin (UTC)</th>
            <th>Mw</th>
            <th>Depth</th>
          </tr>
        </thead>
        <tbody>
          <For each={props.rows}>
            {(r) => (
              <tr>
                <td>
                  <a href={pathOf(r.id)}>{r.place || r.id}</a>
                </td>
                <td>{r.when}</td>
                <td>{r.magnitude.toFixed(1)}</td>
                <td>{r.depth.toFixed(0)} km</td>
              </tr>
            )}
          </For>
        </tbody>
      </table>
    </Show>
  )
}
