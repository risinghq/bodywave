import { createEffect, Show } from 'solid-js'
import events from 'virtual:events'

/** The first page: what the site does, where to start and what a result looks
 * like. The sidebar already lists the worked events, so this page shows one. */
export function HomePage() {
  createEffect(
    () => 0,
    () => {
      document.title = 'bodywave'
    },
  )
  const sample = events[0]
  return (
    <article class="home">
      <header class="hero">
        <h1>Find how a fault moved, from your browser</h1>
        <p class="lede">
          bodywave fits the P and SH waves that an earthquake sends around the Earth. Pick a recent
          large earthquake and the page runs the inversion on your machine.
        </p>
        <a class="button" href="/run">
          Run an earthquake
        </a>
      </header>
      <ol class="steps">
        <li>
          <h2>Fetch</h2>
          <p>The page downloads the event from USGS and its stations and records from EarthScope.</p>
        </li>
        <li>
          <h2>Invert</h2>
          <p>Your browser builds the Green's functions and fits the moment tensor and the slip.</p>
        </li>
        <li>
          <h2>Read</h2>
          <p>The solution and its waveform fit appear here, with a command to rerun it in the viewer.</p>
        </li>
      </ol>
      <Show when={sample}>
        {(s) => (
          <figure class="showcase">
            <img
              src={`/events/${s().name}/solution.svg`}
              alt={`Moment tensor solution and station map for ${s().title}`}
              width="800"
              height="490"
            />
            <figcaption>
              <a href={`/${s().name}`}>{s().title}</a>, one of the worked events. Their settings were
              tuned by hand, so a fresh run of the same event can differ.
            </figcaption>
          </figure>
        )}
      </Show>
    </article>
  )
}
