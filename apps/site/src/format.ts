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
export function mechanism(e: Event): string {
  return [e.strike, e.dip, e.rake].map((x) => Math.round(x)).join('/')
}

const SUPERSCRIPT = '⁰¹²³⁴⁵⁶⁷⁸⁹'

/** "2.99 × 10¹⁹ N m". */
export function moment(e: Event): string {
  const exponent = Math.floor(Math.log10(e.moment))
  const digits = [...String(exponent)].map((d) => SUPERSCRIPT[Number(d)]).join('')
  return `${(e.moment / 10 ** exponent).toFixed(2)} × 10${digits} N m`
}

/** "416 KB". */
export function size(bytes: number): string {
  if (bytes < 1000) return `${bytes} B`
  if (bytes < 1e6) return `${Math.round(bytes / 1000)} KB`
  return `${(bytes / 1e6).toFixed(1)} MB`
}

/** Narrow screens scroll a wide figure rather than shrink its labels past
 * reading: it keeps at least half its drawn width, and at least 720 px. */
export function minWidth(width: number): string {
  return `${Math.min(width, Math.max(720, Math.round(width / 2)))}px`
}
