import type { Event } from './event'

/** "2013-09-25 16:42 UTC". */
export function origin(e: Event): string {
  return `${e.origin.slice(0, 10)} ${e.origin.slice(11, 16)} UTC`
}

/** "15.84° S, 74.51° W". */
export function place(e: Event): string {
  const lat = `${Math.abs(e.latitude).toFixed(2)}° ${e.latitude < 0 ? 'S' : 'N'}`
  const lon = `${Math.abs(e.longitude).toFixed(2)}° ${e.longitude < 0 ? 'W' : 'E'}`
  return `${lat}, ${lon}`
}

/** "120/53/100", in degrees. */
export function mechanism(e: Pick<Event, 'strike' | 'dip' | 'rake'>): string {
  return [e.strike, e.dip, e.rake].map((x) => Math.round(x)).join('/')
}

const SUPERSCRIPT = '⁰¹²³⁴⁵⁶⁷⁸⁹'

/** "10¹⁹", for an exponent of zero or more. */
export function power(exponent: number): string {
  return `10${[...String(exponent)].map((d) => SUPERSCRIPT[Number(d)]).join('')}`
}

/** "2.99 × 10¹⁹". */
export function scientific(x: number): string {
  const exponent = Math.floor(Math.log10(x))
  return `${(x / 10 ** exponent).toFixed(2)} × ${power(exponent)}`
}

/** "2.99 × 10¹⁹ N m". */
export function moment(e: { moment: number }): string {
  return `${scientific(e.moment)} N m`
}

/** "416 KB". */
export function size(bytes: number): string {
  if (bytes < 1000) return `${bytes} B`
  if (bytes < 1e6) return `${Math.round(bytes / 1000)} KB`
  return `${(bytes / 1e6).toFixed(1)} MB`
}

/** The narrowest a figure of this drawn width is shown before it scrolls. The
 * crate sets its smallest labels at 10 px, which stop being legible below this. */
export function minWidth(width: number): string {
  return `${Math.round(width * 0.85)}px`
}
