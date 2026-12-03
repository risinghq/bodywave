import { createEffect, For } from 'solid-js'
import events from 'virtual:events'
import { mechanism, origin, place } from '../format'

export function Home() {
  createEffect(
    () => 'bodywave',
    (title) => {
      document.title = title
    },
  )
  return (
    <>
      <h1>Worked events</h1>
      <p class="lead">
        bodywave inverts teleseismic P and SH body waves for earthquake sources with the
        Kikuchi-Kanamori method. Each event below was run from its event file in the{' '}
        <a href="https://github.com/risinghq/bodywave/tree/master/events">repository</a>; the{' '}
        <a href="https://github.com/risinghq/bodywave/blob/master/docs/results.md">results</a>{' '}
        compare them with the USGS and IGP solutions.
      </p>
      <ul class="events">
        <For each={events}>
          {(e) => (
            <li>
              <a href={`/${e.name}`}>
                <span class="title">{e.title}</span>
                <span class="mw">Mw {e.magnitude.toFixed(2)}</span>
                <span class="meta">{origin(e)}</span>
                <span class="meta">
                  {place(e)}, {e.depth} km deep
                </span>
                <span class="meta">strike/dip/rake {mechanism(e)}</span>
              </a>
            </li>
          )}
        </For>
      </ul>
    </>
  )
}
