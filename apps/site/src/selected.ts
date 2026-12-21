import events from 'virtual:events'
import type { Event } from './event'

/** The event named by `/NAME`; undefined for any other path. */
export function selected(pathname: string): Event | undefined {
  const name = pathname.replace(/^\/|\/$/g, '')
  return events.find((e) => e.name === name)
}
