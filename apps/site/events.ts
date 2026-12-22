import { readdirSync, readFileSync, statSync } from 'node:fs'
import { extname, join } from 'node:path'
import type { Plugin } from 'vite'
import type { Entry, Solution } from './src/event.ts'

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

export interface Roots {
  /** The folder of events tuned by hand. */
  worked: string
  /** The folder of large earthquakes run untuned. */
  large: string
  /** A JSON file that maps each event's name to its USGS id and magnitude. */
  usgs: string
}

/** An event and the folder it was read from. */
type Held = Entry & { dir: string }

/**
 * Exposes the events under both roots as `virtual:events`, serves their files
 * under /events/NAME/ in dev and copies them there in the build. Each event
 * folder must hold the solution.json that `bodywave run` writes.
 */
export function events(roots: Roots): Plugin {
  return {
    name: 'bodywave-events',
    resolveId(id) {
      return id === ID ? RESOLVED : undefined
    },
    load(id) {
      if (id !== RESOLVED) return
      const list = read(roots)
      this.addWatchFile(roots.usgs)
      for (const e of list) this.addWatchFile(join(e.dir, 'solution.json'))
      return `export default ${JSON.stringify(list.map(({ dir: _, ...entry }) => entry))}`
    },
    configureServer(server) {
      server.middlewares.use('/events.json', (_, res) => {
        res.setHeader('Content-Type', PUBLISHED['.json'])
        res.end(index(read(roots)))
      })
      server.middlewares.use('/events', (req, res, next) => {
        const [name, file, ...rest] = (req.url ?? '').split('?')[0].split('/').filter(Boolean)
        const type = PUBLISHED[extname(file ?? '')]
        if (!name || !file || rest.length || !type) return next()
        const dir = [roots.worked, roots.large]
          .map((root) => join(root, name))
          .find((d) => published(d).includes(file))
        if (!dir) return next()
        res.setHeader('Content-Type', type)
        res.end(readFileSync(join(dir, file)))
      })
    },
    generateBundle() {
      const list = read(roots)
      this.emitFile({ type: 'asset', fileName: 'events.json', source: index(list) })
      for (const e of list) {
        for (const file of e.files) {
          this.emitFile({
            type: 'asset',
            fileName: `events/${e.name}/${file.name}`,
            source: readFileSync(join(e.dir, file.name)),
          })
        }
      }
    },
  }
}

/** /events.json, which viewers up to 0.0.4 read to download the worked events
 * from /events/NAME/: each event's name and title. Later viewers carry the
 * events instead. */
function index(list: Held[]): string {
  return JSON.stringify(
    list.filter((e) => e.worked).map((e) => ({ name: e.name, title: e.event.title })),
  )
}

/** The events under both roots, newest first. */
function read({ worked, large, usgs }: Roots): Held[] {
  const listed: Record<string, Entry['usgs']> = JSON.parse(readFileSync(usgs, 'utf8'))
  const under = (root: string, tuned: boolean) =>
    readdirSync(root, { withFileTypes: true })
      .filter((d) => d.isDirectory() && published(join(root, d.name)).includes('event.toml'))
      .map(({ name }) => {
        if (!listed[name]) throw new Error(`${usgs} has no entry for ${name}`)
        return { ...entry(join(root, name)), name, usgs: listed[name], worked: tuned }
      })
  return [...under(worked, true), ...under(large, false)].sort((a, b) =>
    b.event.origin.localeCompare(a.event.origin),
  )
}

function entry(dir: string): Pick<Held, 'dir' | 'event' | 'magnitude' | 'files'> {
  const files = published(dir)
  if (!files.includes('solution.json')) {
    throw new Error(`${dir} has no solution.json; run \`bodywave run ${dir}\` first`)
  }
  const { event, magnitude }: Solution = JSON.parse(
    readFileSync(join(dir, 'solution.json'), 'utf8'),
  )
  return {
    dir,
    event,
    magnitude,
    files: files.map((name) => ({ name, bytes: statSync(join(dir, name)).size })),
  }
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
