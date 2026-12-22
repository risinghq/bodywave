import { useLocation, useNavigate } from '@solidjs/router'
import { For } from 'solid-js'
import { selected, worked } from './selected'

export function Bar() {
  return (
    <header class="bar">
      <a class="brand" href="/">
        <img src="/favicon.svg" alt="" width="24" height="24" />
        bodywave
      </a>
      <nav aria-label="Project">
        <a href="https://github.com/risinghq/bodywave/blob/master/docs/results.md">Results</a>
        <a href="https://github.com/risinghq/bodywave">Source</a>
      </nav>
    </header>
  )
}

/** The pages of the site. A phone gets a select in place of the list. */
export function Sidebar() {
  const location = useLocation()
  const navigate = useNavigate()
  const current = () => selected(location.pathname)?.name
  const finding = () => location.pathname === '/' || location.pathname.startsWith('/run')
  /** The option for this page. A run or a missing page has none, so that every option leads away from it. */
  const listed = () => {
    if (location.pathname === '/' || location.pathname === '/run') return '/'
    const event = selected(location.pathname)
    return event?.worked ? `/${event.name}` : ''
  }
  return (
    <div class="sidebar">
      <nav class="pages" aria-label="Pages">
        <a href="/" aria-current={finding() ? 'page' : undefined}>
          Find an earthquake
        </a>
        <p id="worked">Worked events</p>
        <ul aria-labelledby="worked">
          <For each={worked}>
            {(e) => (
              <li>
                <a href={`/${e.name}`} aria-current={current() === e.name ? 'page' : undefined}>
                  {e.event.title}
                </a>
              </li>
            )}
          </For>
        </ul>
      </nav>
      <select
        class="pick"
        aria-label="Page"
        value={listed()}
        onChange={(ev) => navigate(ev.currentTarget.value)}
      >
        <option value="" disabled hidden>
          Choose a page
        </option>
        <option value="/">Find an earthquake</option>
        <optgroup label="Worked events">
          <For each={worked}>{(e) => <option value={`/${e.name}`}>{e.event.title}</option>}</For>
        </optgroup>
      </select>
    </div>
  )
}
