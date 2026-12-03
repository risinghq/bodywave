/** One worked event as the site shows it, read from its folder at build. */
export interface Event {
  /** The event's folder name, which is also its path on the site. */
  name: string
  title: string
  /** ISO 8601, UTC. */
  origin: string
  latitude: number
  longitude: number
  /** km. */
  depth: number
  /** The title of the velocity structure the solution used. */
  structure: string
  magnitude: number
  /** N m. */
  moment: number
  variance: number
  strike: number
  dip: number
  rake: number
  figures: Figure[]
  files: File[]
}

export interface Figure {
  name: string
  width: number
  height: number
}

export interface File {
  name: string
  bytes: number
}
