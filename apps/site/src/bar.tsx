import { useLocation, useNavigate } from '@solidjs/router'
import { For } from 'solid-js'
import events from 'virtual:events'
import { selected } from './selected'

/** The top bar: the brand, the project's links and the worked events as a
 * timeline. A phone gets a select in place of the timeline. */
export function Bar() {
  const location = useLocation()
  const navigate = useNavigate()
  const current = () => selected(location.pathname)?.name
  return (
    <header class="bar">
      <a class="brand" href="/">
        <img src="/favicon.svg" alt="" width="24" height="24" />
        bodywave
      </a>
      <nav class="links" aria-label="Project">
        <a href="https://github.com/risinghq/bodywave">Source</a>
        <a href="https://github.com/risinghq/bodywave/blob/master/docs/results.md">Results</a>
      </nav>
      <nav class="years" aria-label="Worked events">
        <For each={events}>
          {(e) => (
            <a href={`/${e.name}`} aria-current={current() === e.name ? 'page' : undefined}>
              <span>{e.origin.slice(0, 4)}</span>
              {e.title}
            </a>
          )}
        </For>
      </nav>
      <select
        class="pick"
        aria-label="Worked events"
        value={current() ?? ''}
        onChange={(ev) => ev.currentTarget.value && navigate(`/${ev.currentTarget.value}`)}
      >
        <option value="">Worked events</option>
        <For each={events}>
          {(e) => (
            <option value={e.name}>
              {e.origin.slice(0, 4)} {e.title}
            </option>
          )}
        </For>
      </select>
    </header>
  )
}
