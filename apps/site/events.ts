import { readdirSync, readFileSync, statSync } from 'node:fs'
import { extname, join } from 'node:path'
import type { Plugin } from 'vite'
import type { Event } from './src/event.ts'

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
      for (const e of list) {
        this.addWatchFile(join(root, e.name, 'solution.json'))
        if (e.slip) this.addWatchFile(join(root, e.name, 'slip.json'))
      }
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
  return JSON.stringify(list.map((e) => ({ name: e.name, title: e.event.title })))
}

/** The events under `root`, newest first. */
function read(root: string): Event[] {
  return readdirSync(root, { withFileTypes: true })
    .filter((d) => d.isDirectory() && published(join(root, d.name)).includes('event.toml'))
    .map((d) => event(root, d.name))
    .sort((a, b) => b.event.origin.localeCompare(a.event.origin))
}

function event(root: string, name: string): Event {
  const dir = join(root, name)
  const files = published(dir)
  if (!files.includes('solution.json')) {
    throw new Error(`${dir} has no solution.json; run \`bodywave run ${dir}\` first`)
  }
  const json = (file: string) => JSON.parse(readFileSync(join(dir, file), 'utf8'))
  return {
    ...json('solution.json'),
    name,
    slip: files.includes('slip.json') ? json('slip.json') : undefined,
    files: files.map((f) => ({ name: f, bytes: statSync(join(dir, f)).size })),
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
