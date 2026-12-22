/** What the site reads from the files a run writes. The crate documents them in
 * docs/events.md; these types name the parts the pages use. */

/** Two slip directions fit one mechanism; this is the first the run reports. */
export interface Mechanism {
  /** N m. */
  moment: number
  strike: number
  dip: number
  rake: number
}

/** N m, in the up, south, east frame. */
export interface Tensor {
  mrr: number
  mtt: number
  mpp: number
  mrt: number
  mrp: number
  mtp: number
}

/** solution.json: the point sources that explain the waves. */
export interface Solution {
  event: {
    title: string
    /** ISO 8601, UTC. */
    origin: string
    latitude: number
    longitude: number
    /** km. */
    depth: number
  }
  /** The title of the velocity structure the solution used. */
  structure: string
  magnitude: number
  variance: number
  mechanism: Mechanism
  /** The sum of the subevents' tensors. */
  tensor: Tensor
  /** Seconds: a subevent's moment rate rises over t1, holds until t2, and falls over t1. */
  time_function: { t1: number; t2: number }
  subevents: Subevent[]
  stations: Station[]
}

/** One patch of the rupture. */
export interface Subevent {
  /** s after the origin, when the patch starts to slip. */
  time: number
  /** km along the fault grid from the hypocentre; negative is the other way. */
  distance: number
  /** deg clockwise from north, along the grid. */
  azimuth: number
  depth: number
  mechanism: Mechanism
  tensor: Tensor
}

export interface Station {
  name: string
  /** deg of arc from the epicentre. */
  distance: number
  /** deg clockwise from north. */
  azimuth: number
  weight: number
}

/** slip.json: how far each cell of the fault slid. */
export interface Slip {
  magnitude: number
  moment: number
  variance: number
  plane: {
    strike: number
    dip: number
    /** km, of the hypocentre. */
    depth: number
    along_strike: Axis
    down_dip: Axis
  }
  /** `values` in N m/s, one every `interval` seconds from the origin. */
  moment_rate: { interval: number; values: number[] }
  cells: Cell[]
}

/** A side of the fault grid. The hypocentre is in cell `reference`, from 1. */
export interface Axis {
  count: number
  reference: number
  /** km. */
  spacing: number
}

/** The centre of a cell, in km from the hypocentre along strike and down dip. */
export interface Cell {
  x: number
  y: number
  depth: number
  /** m. */
  slip: number
  /** deg, up from the strike direction. */
  rake: number
}

/** waveforms.json and slip-waveforms.json: each record beside its prediction. */
export interface Waveforms {
  /** s between samples. */
  interval: number
  stations: Trace[]
}

export interface Trace {
  name: string
  phase: string
  distance: number
  azimuth: number
  weight: number
  /** Micrometres of ground movement. */
  observed: number[]
  synthetic: number[]
}

/** One event the site holds, from its folder at build: what the lists need.
 * The event's page fetches the rest from its files. */
export interface Entry extends Pick<Solution, 'event' | 'magnitude'> {
  /** The event's folder name, which is also its path on the site. */
  name: string
  /** The USGS catalogue's id and magnitude for the event. */
  usgs: { id: string; magnitude: number }
  /** Whether its settings were tuned by hand. The rest ran as `bodywave new` wrote them. */
  worked: boolean
  files: File[]
}

/** What an event's page draws first. */
export interface Result {
  solution: Solution
  slip?: Slip
}

export interface File {
  name: string
  bytes: number
}
