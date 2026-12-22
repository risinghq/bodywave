/** The USGS event service. The page asks it directly for a search the reader
 * makes, and the site's Worker asks it for the front page's list. */
const SERVICE = 'https://earthquake.usgs.gov/fdsnws/event/1/query'

/** The front page's list, which the Worker and the dev server answer. */
export const RECENT = '/recent.json'
export const RECENT_MAGNITUDE = 7

export interface Listed {
  id: string
  /** Origin time, UTC, to the minute. */
  when: string
  magnitude: number
  /** Kilometres. */
  depth: number
  place: string
}

interface Feature {
  id: string
  geometry: { coordinates: [longitude: number, latitude: number, depth: number] }
  properties: { time: number; mag: number; place: string | null }
}

/** The date a year ago, where the front page's list starts. */
export function yearAgo(): string {
  return new Date(Date.now() - 365 * 864e5).toISOString().slice(0, 10)
}

/** The earthquakes with a moment tensor since `from`, newest first. An error
 * names the URL, from which `explain` tells the service. */
export async function search(
  from: string,
  magnitude: number,
  init?: RequestInit,
): Promise<Listed[]> {
  const url = `${SERVICE}?${new URLSearchParams({
    format: 'geojson',
    producttype: 'moment-tensor',
    orderby: 'time',
    starttime: from,
    minmagnitude: String(magnitude),
    limit: '50',
  })}`
  const response = await fetch(url, init).catch((e: unknown) => {
    throw new Error(`${url}: ${e instanceof Error ? e.message : e}`)
  })
  if (!response.ok) throw new Error(`${url}: http status: ${response.status}`)
  const { features } = (await response.json()) as { features: Feature[] }
  return features.map(({ id, geometry, properties }) => ({
    id,
    when: new Date(properties.time).toISOString().slice(0, 16).replace('T', ' '),
    magnitude: properties.mag,
    depth: geometry.coordinates[2],
    place: properties.place ?? '',
  }))
}

/** The response to `RECENT`: a year of large earthquakes. A failure carries
 * its message as the body. */
export async function recent(init?: RequestInit): Promise<Response> {
  try {
    return Response.json(await search(yearAgo(), RECENT_MAGNITUDE, init), {
      headers: { 'Cache-Control': 'public, max-age=300' },
    })
  } catch (e) {
    return new Response(e instanceof Error ? e.message : String(e), {
      status: 502,
      headers: { 'Cache-Control': 'no-store' },
    })
  }
}
