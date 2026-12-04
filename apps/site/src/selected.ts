import events from 'virtual:events'
import type { Event } from './event'

/** The event a path shows: the newest at `/`, as the viewer opens on its
 * first row, and the one named by `/NAME`; undefined for any other path. */
export function selected(pathname: string): Event | undefined {
  const name = pathname.replace(/^\/|\/$/g, '')
  return name ? events.find((e) => e.name === name) : events[0]
}
