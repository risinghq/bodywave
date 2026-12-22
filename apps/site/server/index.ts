import { RECENT, recent } from '../src/usgs.ts'

interface Env {
  ASSETS: { fetch: (request: Request) => Promise<Response> }
}

/** Cloudflare keeps USGS's answer for an hour, so visitors near one data
 * centre share one request. A failed answer is not kept. */
const HOURLY: RequestInit & { cf: unknown } = {
  cf: { cacheEverything: true, cacheTtlByStatus: { '200-299': 3600, '300-599': 0 } },
}

export default {
  fetch(request: Request, env: Env): Promise<Response> {
    if (new URL(request.url).pathname === RECENT) return recent(HOURLY)
    return env.ASSETS.fetch(request)
  },
}
