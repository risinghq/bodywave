import { useLocation } from '@solidjs/router'
import { For } from 'solid-js'
import events from 'virtual:events'
import { selected } from './selected'

/** The event list, as the viewer's sidebar: the brand, one row per event with
 * the shown event highlighted, then what the events are. */
export function Sidebar() {
  const location = useLocation()
  const current = () => (location.pathname.startsWith('/run') ? undefined : selected(location.pathname)?.name)
  return (
    <aside class="sidebar">
      <div class="top">
        <a class="brand" href="/">
          <img src="/favicon.svg" alt="" width="22" height="22" />
          bodywave
        </a>
        <a class="source" href="https://github.com/risinghq/bodywave">
          Source
        </a>
      </div>
      <a class="run" href="/run" aria-current={location.pathname.startsWith('/run') ? 'page' : undefined}>
        Run an earthquake
      </a>
      <nav class="events" aria-label="Worked events">
        <For each={events}>
          {(e) => (
            <a
              href={`/${e.name}`}
              class={{ selected: current() === e.name }}
              aria-current={current() === e.name ? 'page' : undefined}
            >
              <span class="title">{e.title}</span>
              <span class="meta">
                {e.origin.slice(0, 10)} · Mw {e.magnitude.toFixed(1)}
              </span>
            </a>
          )}
        </For>
      </nav>
      <p class="about">
        Kikuchi-Kanamori inversions of teleseismic P and SH waves, each run from its{' '}
        <a href="https://github.com/risinghq/bodywave/tree/master/events">event file</a>. The{' '}
        <a href="https://github.com/risinghq/bodywave/blob/master/docs/results.md">results</a>{' '}
        compare them with the USGS and IGP solutions.
      </p>
    </aside>
  )
}
