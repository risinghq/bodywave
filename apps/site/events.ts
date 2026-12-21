import { readdirSync, readFileSync } from 'node:fs'
import { extname, join } from 'node:path'
import type { Plugin } from 'vite'
import type { Event, Figure, Subevent } from './src/event.ts'

/** The files of an event folder the site serves, by extension. The fort.*
 * files and the sweep's structure folders stay out. */
const PUBLISHED: Record<string, string> = {
  '.csv': 'text/csv; charset=utf-8',
  '.json': 'application/json',
  '.mseed': 'application/octet-stream',
  '.svg': 'image/svg+xml',
  '.toml': 'text/plain; charset=utf-8',
  '.xml': 'application/xml',
}

const ID = 'virtual:events'
const RESOLVED = '\0' + ID

/**
 * Exposes the events under `root` as `virtual:events`, serves their files
 * under /events/NAME/ in dev and copies them there in the build. Each event
 * folder must hold the solution.json that `bodywave run` writes.
 */
export function events(root: string): Plugin {
  return {
    name: 'bodywave-events',
    resolveId(id) {
      return id === ID ? RESOLVED : undefined
    },
    load(id) {
      if (id !== RESOLVED) return
      const list = read(root)
      for (const e of list) this.addWatchFile(join(root, e.name, 'solution.json'))
      return `export default ${JSON.stringify(list)}`
    },
    configureServer(server) {
      server.middlewares.use('/events.json', (_, res) => {
        res.setHeader('Content-Type', PUBLISHED['.json'])
        res.end(index(read(root)))
      })
      server.middlewares.use('/events', (req, res, next) => {
        const [name, file, ...rest] = (req.url ?? '').split('?')[0].split('/').filter(Boolean)
        const type = PUBLISHED[extname(file ?? '')]
        if (!name || !file || rest.length || !type || !published(join(root, name)).includes(file)) {
          return next()
        }
        res.setHeader('Content-Type', type)
        res.end(readFileSync(join(root, name, file)))
      })
    },
    generateBundle() {
      const list = read(root)
      this.emitFile({ type: 'asset', fileName: 'events.json', source: index(list) })
      for (const e of list) {
        for (const file of e.files) {
          this.emitFile({
            type: 'asset',
            fileName: `events/${e.name}/${file.name}`,
            source: readFileSync(join(root, e.name, file.name)),
          })
        }
      }
    },
  }
}

/** /events.json, which viewers up to 0.0.4 read to download the events
 * from /events/NAME/: each event's name and title. Later viewers carry the
 * events instead. */
function index(list: Event[]): string {
  return JSON.stringify(list.map((e) => ({ name: e.name, title: e.title })))
}

/** The events under `root`, newest first. */
function read(root: string): Event[] {
  return readdirSync(root, { withFileTypes: true })
    .filter((d) => d.isDirectory() && published(join(root, d.name)).includes('event.toml'))
    .map((d) => event(root, d.name))
    .sort((a, b) => b.origin.localeCompare(a.origin))
}

function event(root: string, name: string): Event {
  const dir = join(root, name)
  const files = published(dir)
  if (!files.includes('solution.json')) {
    throw new Error(`${dir} has no solution.json; run \`bodywave run ${dir}\` first`)
  }
  const s = JSON.parse(readFileSync(join(dir, 'solution.json'), 'utf8'))
  return {
    name,
    title: s.event.title,
    origin: s.event.origin,
    latitude: s.event.latitude,
    longitude: s.event.longitude,
    depth: s.event.depth,
    structure: s.structure,
    magnitude: s.magnitude,
    moment: s.mechanism.moment,
    variance: s.variance,
    strike: s.mechanism.strike,
    dip: s.mechanism.dip,
    rake: s.mechanism.rake,
    timeFunction: timeFunction(dir),
    subevents: s.subevents.map((x: Subevent & { mechanism: Subevent }) => ({
      time: x.time,
      distance: x.distance,
      azimuth: x.azimuth,
      depth: x.depth,
      moment: x.mechanism.moment,
      strike: x.mechanism.strike,
      dip: x.mechanism.dip,
      rake: x.mechanism.rake,
      tensor: x.tensor,
    })),
    stations: s.stations,
    figures: files.filter((f) => f.endsWith('.svg')).map((f) => figure(dir, f)),
    files: files.map((f) => ({ name: f, bytes: readFileSync(join(dir, f)).byteLength })),
  }
}

/** `time_function = { shape = "trapezoid", t1 = 4, t2 = 8 }` in event.toml. */
function timeFunction(dir: string): { t1: number; t2: number } {
  const toml = readFileSync(join(dir, 'event.toml'), 'utf8')
  const m = /time_function\s*=\s*\{[^}]*t1\s*=\s*([\d.]+)[^}]*t2\s*=\s*([\d.]+)/.exec(toml)
  if (!m) throw new Error(`${join(dir, 'event.toml')}: no trapezoid time_function with t1 and t2`)
  return { t1: Number(m[1]), t2: Number(m[2]) }
}

function published(dir: string): string[] {
  try {
    return readdirSync(dir, { withFileTypes: true })
      .filter((f) => f.isFile() && extname(f.name) in PUBLISHED)
      .map((f) => f.name)
      .sort()
  } catch {
    return []
  }
}

/** The figure's size, from the width and height its svg element declares. */
function figure(dir: string, name: string): Figure {
  const head = readFileSync(join(dir, name), 'utf8').slice(0, 500)
  const width = /<svg[^>]*\swidth="([\d.]+)"/.exec(head)
  const height = /<svg[^>]*\sheight="([\d.]+)"/.exec(head)
  if (!width || !height) throw new Error(`${join(dir, name)}: no width and height on <svg>`)
  return { name, width: Number(width[1]), height: Number(height[1]) }
}
