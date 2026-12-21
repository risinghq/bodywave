import { createEffect, For } from 'solid-js'
import events from 'virtual:events'

/** The first page: what the site does and where to start. */
export function HomePage() {
  createEffect(
    () => 0,
    () => {
      document.title = 'bodywave'
    },
  )
  return (
    <article>
      <h1>Earthquake source inversions in your browser</h1>
      <p>
        bodywave fits the P and SH waves that an earthquake sends around the Earth to find how the
        fault moved. Pick any recent large earthquake and the page fetches its stations and
        records, runs the inversion on your machine and draws the solution.
      </p>
      <p>
        <a class="button primary" href="/run">
          Run an earthquake
        </a>
      </p>
      <h2>Worked events</h2>
      <p>
        These earthquakes were run with settings tuned by hand, so a fresh run of the
        same event can differ from them.
      </p>
      <ul class="files">
        <For each={events}>
          {(e) => (
            <li>
              <a href={`/${e.name}`}>{e.title}</a>
              <span>
                {e.origin.slice(0, 10)} · Mw {e.magnitude.toFixed(1)}
              </span>
            </li>
          )}
        </For>
      </ul>
    </article>
  )
}
