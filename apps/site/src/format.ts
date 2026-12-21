import type { Mechanism, Solution } from './event'

/** "2013-09-25 16:42 UTC". */
export function origin({ event }: Pick<Solution, 'event'>): string {
  return `${event.origin.slice(0, 10)} ${event.origin.slice(11, 16)} UTC`
}

/** "15.84° S, 74.51° W". */
export function place({ event }: Pick<Solution, 'event'>): string {
  const lat = `${Math.abs(event.latitude).toFixed(2)}° ${event.latitude < 0 ? 'S' : 'N'}`
  const lon = `${Math.abs(event.longitude).toFixed(2)}° ${event.longitude < 0 ? 'W' : 'E'}`
  return `${lat}, ${lon}`
}

/** "120/53/100", in degrees. */
export function mechanism(m: Pick<Mechanism, 'strike' | 'dip' | 'rake'>): string {
  return [m.strike, m.dip, m.rake].map((x) => Math.round(x)).join('/')
}

const POINTS = [
  'north',
  'northeast',
  'east',
  'southeast',
  'south',
  'southwest',
  'west',
  'northwest',
]

/** "northwest", for degrees clockwise from north. */
export function compass(degrees: number): string {
  return POINTS[(((Math.round(degrees / 45) % 8) + 8) % 8)]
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

/** Text with its number ranges on an en dash that a line cannot break at. */
export function ranges(text: string): string {
  return text.replace(/(\d)-(\d)/g, '$1\u2060–\u2060$2')
}

/** "416 KB". */
export function size(bytes: number): string {
  if (bytes < 1000) return `${bytes} B`
  if (bytes < 1e6) return `${Math.round(bytes / 1000)} KB`
  return `${(bytes / 1e6).toFixed(1)} MB`
}
