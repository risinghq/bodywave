import events from 'virtual:events'
import type { Entry } from './event'

/** The events tuned by hand, newest first. */
export const worked = events.filter((e) => e.worked)

/** The large earthquakes run with the settings `bodywave new` writes, newest first. */
export const large = events.filter((e) => !e.worked)

/** The event named by `/NAME`; undefined for any other path. */
export function selected(pathname: string): Entry | undefined {
  const name = pathname.replace(/^\/|\/$/g, '')
  return events.find((e) => e.name === name)
}

/** Where a USGS event opens: its finished page, or a run when the site has none. */
export function pathOf(id: string): string {
  const held = events.find((e) => e.usgs.id === id)
  return held ? `/${held.name}` : `/run/${id}`
}
