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
  /** Seconds: a subevent's moment rate rises over t1, holds until t2, and falls over t1. */
  timeFunction: { t1: number; t2: number }
  subevents: Subevent[]
  stations: Station[]
  figures: Figure[]
  files: File[]
}

/** One patch of the rupture, as `bodywave run` writes it to solution.json. */
export interface Subevent {
  /** s after the origin, when the patch starts to slip. */
  time: number
  /** km along the fault grid from the hypocentre; negative is the other way. */
  distance: number
  /** deg clockwise from north, along the grid. */
  azimuth: number
  depth: number
  /** N m. */
  moment: number
  strike: number
  dip: number
  rake: number
  /** N m, in the up, south, east frame. */
  tensor: { mrr: number; mtt: number; mpp: number; mrt: number; mrp: number; mtp: number }
}

export interface Station {
  name: string
  /** deg of arc from the epicentre. */
  distance: number
  /** deg clockwise from north. */
  azimuth: number
  weight: number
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
